mod email;
mod server;
mod store;
mod worker;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::{env, future::Future, path::PathBuf};
use tokio::fs;
use worker::BrowserWorker;

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone)]
pub struct Config {
    pub data_dir: PathBuf,
    pub host: String,
    pub port: u16,
    pub api_token: Option<String>,
    pub mailpit_url: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub mail_domain: String,
    pub node_modules: PathBuf,
    pub mail_worker: PathBuf,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let home = env::var_os("HOME")
            .or_else(|| env::var_os("USERPROFILE"))
            .ok_or("HOME / USERPROFILE is not set")?;
        let data_dir = env::var_os("LITE_BROWSER_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(home).join(".lite-browser"));
        Ok(Self {
            data_dir,
            host: env::var("LITE_BROWSER_HOST").unwrap_or_else(|_| "127.0.0.1".into()),
            port: env::var("LITE_BROWSER_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8787),
            api_token: env::var("LITE_BROWSER_API_TOKEN")
                .ok()
                .filter(|v| !v.is_empty()),
            mailpit_url: env::var("MAILCASE_MAILPIT_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:8025".into()),
            smtp_host: env::var("LITE_BROWSER_SMTP_HOST").unwrap_or_else(|_| "127.0.0.1".into()),
            smtp_port: env::var("LITE_BROWSER_SMTP_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1025),
            mail_domain: env::var("LITE_BROWSER_MAIL_DOMAIN")
                .unwrap_or_else(|_| "mailcase.test".into()),
            node_modules: env::var_os("LITE_BROWSER_NODE_MODULES")
                .map(PathBuf::from)
                .unwrap_or_else(|| env::current_dir().unwrap_or_default().join("node_modules")),
            mail_worker: env::var_os("LITE_BROWSER_MAIL_WORKER")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    env::current_dir()
                        .unwrap_or_default()
                        .join("src/mail-worker.ts")
                }),
        })
    }
}

/// 启动 HTTP/MCP 服务，直到 `shutdown` 完成。CLI 与桌面 App 共用这一个入口。
pub async fn serve(
    config: Config,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> Result<(), BoxError> {
    fs::create_dir_all(&config.data_dir).await?;
    if !matches!(config.host.as_str(), "127.0.0.1" | "localhost" | "::1")
        && config
            .api_token
            .as_deref()
            .is_none_or(|token| token.len() < 32 || token.starts_with("replace-"))
    {
        return Err("Set LITE_BROWSER_API_TOKEN to a unique value of at least 32 characters before binding beyond localhost.".into());
    }
    #[cfg(unix)]
    fs::set_permissions(&config.data_dir, std::fs::Permissions::from_mode(0o700)).await?;
    let listener = tokio::net::TcpListener::bind((config.host.as_str(), config.port)).await?;
    let db = store::open(config.data_dir.join("lite-browser.sqlite"))?;
    let worker_path = config.data_dir.join("browser-worker.mjs");
    fs::write(&worker_path, include_str!("../src/browser-worker.mjs")).await?;
    let worker = BrowserWorker::new(
        worker_path,
        config.data_dir.clone(),
        config.node_modules.clone(),
    );
    let app = server::router(config.clone(), db, worker);
    eprintln!(
        "lite-browser listening on http://{}:{}",
        config.host, config.port
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await?;
    Ok(())
}
