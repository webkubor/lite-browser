//! 轻内核进程管理：一个档案 = 一个内核进程 = 一个代理出口（见 docs/rfcs/0004）。
//! 两个内核的代理都只能按进程设置，所以按档案各拉一个进程，而不是共享一个进程开多个上下文。

use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{process::Child, process::Command, sync::Mutex};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum EngineKind {
    /// 能渲染、带反检测，用于需要交互和截图的任务。
    Obscura,
    /// 不画像素，只适合读取和抓取。
    Lightpanda,
}

impl EngineKind {
    fn binary(self) -> &'static str {
        match self {
            Self::Obscura => "obscura",
            Self::Lightpanda => "lightpanda",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct StartRequest {
    pub kind: EngineKind,
    pub profile: String,
    #[serde(default)]
    pub proxy: Option<String>,
    /// 留空时按代理出口自动查询时区。
    #[serde(default)]
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EngineInfo {
    pub id: String,
    pub kind: EngineKind,
    pub profile: String,
    pub proxy: Option<String>,
    pub timezone: Option<String>,
    pub exit_country: Option<String>,
    pub port: u16,
    pub cdp_url: String,
    pub pid: Option<u32>,
    pub rss_kb: Option<u64>,
    pub alive: bool,
}

struct Running {
    info: EngineInfo,
    bin: PathBuf,
    child: Child,
}

pub struct EngineManager {
    bin_dir: PathBuf,
    data_dir: PathBuf,
    running: Mutex<HashMap<String, Running>>,
}

impl EngineManager {
    pub fn new(bin_dir: PathBuf, data_dir: PathBuf) -> Self {
        let manager = Self {
            bin_dir,
            data_dir,
            running: Mutex::new(HashMap::new()),
        };
        manager.reap_orphans();
        manager
    }

    /// App 被强杀或崩溃时子进程不会跟着退出；记下内核 pid，下次启动时回收上一轮遗留的进程。
    fn pid_file(&self) -> PathBuf {
        self.data_dir.join("engines").join("running.pids")
    }

    fn reap_orphans(&self) {
        let Ok(text) = std::fs::read_to_string(self.pid_file()) else {
            return;
        };
        for line in text.lines() {
            let Some((pid, bin)) = line.split_once('\t') else {
                continue;
            };
            if let Ok(pid) = pid.parse::<u32>() {
                if process_matches(pid, Path::new(bin)) {
                    kill_pid(pid);
                }
            }
        }
        let _ = std::fs::remove_file(self.pid_file());
    }

    fn save_pids(&self, running: &HashMap<String, Running>) {
        let text: String = running
            .values()
            .filter_map(|r| {
                r.info
                    .pid
                    .map(|pid| format!("{pid}\t{}\n", r.bin.display()))
            })
            .collect();
        let path = self.pid_file();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, text);
    }

    pub fn binary_path(&self, kind: EngineKind) -> PathBuf {
        self.bin_dir
            .join(format!("{}{}", kind.binary(), std::env::consts::EXE_SUFFIX))
    }

    pub async fn start(&self, req: StartRequest) -> Result<EngineInfo, String> {
        let profile = req.profile.trim();
        if profile.is_empty()
            || !profile
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return Err("档案名只能用字母、数字、- 和 _".into());
        }
        let bin = self.binary_path(req.kind);
        if !bin.exists() {
            return Err(format!("本平台没有打包内核 {}", bin.display()));
        }
        let proxy = req
            .proxy
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|p| normalize_proxy(req.kind, p))
            .transpose()?;

        let (exit_country, exit_tz) = match &proxy {
            Some(p) => lookup_exit(p).await?,
            None => (None, None),
        };
        let timezone = req
            .timezone
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(String::from)
            .or(exit_tz);

        let port = free_port().await?;
        let mut cmd = Command::new(&bin);
        cmd.kill_on_drop(true)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // 代理只认显式参数，不继承宿主的 HTTP(S)_PROXY，避免档案悄悄走到系统代理。
            .env_remove("HTTP_PROXY")
            .env_remove("HTTPS_PROXY")
            .env_remove("http_proxy")
            .env_remove("https_proxy")
            .env_remove("ALL_PROXY");
        match req.kind {
            EngineKind::Obscura => {
                let storage = self.data_dir.join("engines").join("obscura").join(profile);
                std::fs::create_dir_all(&storage).map_err(|e| e.to_string())?;
                cmd.args(["serve", "--stealth", "--quiet", "--host", "127.0.0.1"])
                    .args(["--port", &port.to_string()])
                    .arg("--storage-dir")
                    .arg(&storage);
                if let Some(p) = &proxy {
                    cmd.args(["--proxy", p]);
                }
                if let Some(tz) = &timezone {
                    cmd.env("OBSCURA_TIMEZONE", tz);
                }
            }
            EngineKind::Lightpanda => {
                cmd.args(["serve", "--host", "127.0.0.1"])
                    .args(["--port", &port.to_string()])
                    .env("LIGHTPANDA_DISABLE_TELEMETRY", "true");
                if let Some(p) = &proxy {
                    cmd.args(["--http-proxy", p]);
                }
                if let Some(tz) = &timezone {
                    cmd.args(["--timezone", tz]);
                }
            }
        }
        let child = cmd
            .spawn()
            .map_err(|e| format!("启动 {} 失败：{e}", bin.display()))?;
        let pid = child.id();
        let mut running = Running {
            info: EngineInfo {
                id: uuid::Uuid::new_v4().to_string(),
                kind: req.kind,
                profile: profile.to_string(),
                proxy,
                timezone,
                exit_country,
                port,
                cdp_url: format!("http://127.0.0.1:{port}"),
                pid,
                rss_kb: None,
                alive: true,
            },
            bin: bin.clone(),
            child,
        };
        if let Err(e) = wait_ready(port).await {
            let _ = running.child.kill().await;
            return Err(e);
        }
        let info = running.info.clone();
        let mut all = self.running.lock().await;
        all.insert(info.id.clone(), running);
        self.save_pids(&all);
        Ok(info)
    }

    pub async fn list(&self) -> Vec<EngineInfo> {
        let mut running = self.running.lock().await;
        let mut out = Vec::with_capacity(running.len());
        for r in running.values_mut() {
            r.info.alive = matches!(r.child.try_wait(), Ok(None));
            r.info.rss_kb = r.info.pid.filter(|_| r.info.alive).and_then(rss_kb);
            out.push(r.info.clone());
        }
        out.sort_by(|a, b| a.profile.cmp(&b.profile).then(a.port.cmp(&b.port)));
        out
    }

    pub async fn stop(&self, id: &str) -> Result<(), String> {
        let mut all = self.running.lock().await;
        let mut r = all.remove(id).ok_or("内核不存在或已停止")?;
        self.save_pids(&all);
        r.child.kill().await.map_err(|e| e.to_string())
    }

    pub async fn stop_all(&self) {
        let mut all = self.running.lock().await;
        for (_, mut r) in all.drain() {
            let _ = r.child.kill().await;
        }
        let _ = std::fs::remove_file(self.pid_file());
    }
}

/// Obscura 只认 `socks5h://`，`socks5://` 会失败；Lightpanda 只支持 HTTP 代理（见 RFC 004 代理实测）。
fn normalize_proxy(kind: EngineKind, proxy: &str) -> Result<String, String> {
    let lower = proxy.to_ascii_lowercase();
    match kind {
        EngineKind::Obscura if lower.starts_with("socks5://") => {
            Ok(format!("socks5h://{}", &proxy["socks5://".len()..]))
        }
        EngineKind::Obscura
            if lower.starts_with("http://")
                || lower.starts_with("https://")
                || lower.starts_with("socks5h://") =>
        {
            Ok(proxy.to_string())
        }
        EngineKind::Lightpanda if lower.starts_with("http://") || lower.starts_with("https://") => {
            Ok(proxy.to_string())
        }
        EngineKind::Lightpanda => Err("Lightpanda 只支持 http:// 代理".into()),
        EngineKind::Obscura => Err("代理地址需以 http://、https:// 或 socks5h:// 开头".into()),
    }
}

/// 经代理查一次出口，拿到国家和时区，用来对齐档案的时区。
async fn lookup_exit(proxy: &str) -> Result<(Option<String>, Option<String>), String> {
    let client = reqwest::Client::builder()
        .proxy(reqwest::Proxy::all(proxy).map_err(|e| format!("代理地址无效：{e}"))?)
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let v: serde_json::Value = client
        .get("https://ipinfo.io/json")
        .send()
        .await
        .map_err(|e| format!("代理不通，未启动内核：{e}"))?
        .json()
        .await
        .map_err(|e| format!("读取出口信息失败：{e}"))?;
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
    Ok((s("country"), s("timezone")))
}

async fn free_port() -> Result<u16, String> {
    let l = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|e| e.to_string())?;
    l.local_addr().map(|a| a.port()).map_err(|e| e.to_string())
}

async fn wait_ready(port: u16) -> Result<(), String> {
    let url = format!("http://127.0.0.1:{port}/json/version");
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(2))
        .build()
        .map_err(|e| e.to_string())?;
    for _ in 0..60 {
        if client
            .get(&url)
            .send()
            .await
            .is_ok_and(|r| r.status().is_success())
        {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Err("内核 15 秒内没有就绪".into())
}

/// 只回收确实是我们内核的进程，避免 pid 被系统复用后误杀。
#[cfg(unix)]
fn process_matches(pid: u32, bin: &Path) -> bool {
    std::process::Command::new("ps")
        .args(["-o", "comm=", "-p", &pid.to_string()])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == bin.to_string_lossy())
}

#[cfg(windows)]
fn process_matches(pid: u32, bin: &Path) -> bool {
    let Some(name) = bin.file_name().map(|n| n.to_string_lossy().to_lowercase()) else {
        return false;
    };
    std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .output()
        .is_ok_and(|o| {
            String::from_utf8_lossy(&o.stdout)
                .to_lowercase()
                .contains(&name)
        })
}

#[cfg(unix)]
fn kill_pid(pid: u32) {
    let _ = std::process::Command::new("kill")
        .arg(pid.to_string())
        .status();
}

#[cfg(windows)]
fn kill_pid(pid: u32) {
    let _ = std::process::Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/F"])
        .status();
}

#[cfg(not(unix))]
fn rss_kb(_pid: u32) -> Option<u64> {
    None
}

#[cfg(unix)]
fn rss_kb(pid: u32) -> Option<u64> {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// 内核与 App 可执行文件放在同一目录（Tauri 打包 externalBin 时会去掉目标三元组后缀）。
pub fn sidecar_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_default()
}
