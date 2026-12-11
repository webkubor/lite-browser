#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod analytics;
mod engines;
mod feedback;
mod updater;

use engines::{EngineInfo, EngineKind, EngineManager, StartRequest};
use serde::Serialize;
use std::sync::Arc;
use tauri::{Manager, RunEvent, State};
use tokio::sync::oneshot;

/// 桌面版默认端口，避开命令行版的 8787，两者可以同时运行。
const DESKTOP_PORT: u16 = 8797;

struct AppState {
    engines: Arc<EngineManager>,
    service_url: String,
    shutdown: std::sync::Mutex<Option<oneshot::Sender<()>>>,
}

#[derive(Serialize)]
struct ServiceInfo {
    url: String,
    mcp: String,
    data_dir: String,
    engines: Vec<EngineBinary>,
}

#[derive(Serialize)]
struct EngineBinary {
    kind: EngineKind,
    installed: bool,
}

#[tauri::command]
fn service_info(state: State<'_, AppState>) -> ServiceInfo {
    let data_dir = lite_browser::Config::from_env()
        .map(|c| c.data_dir.display().to_string())
        .unwrap_or_default();
    ServiceInfo {
        mcp: format!("{}/mcp", state.service_url),
        url: state.service_url.clone(),
        data_dir,
        engines: [EngineKind::Obscura, EngineKind::Lightpanda]
            .into_iter()
            .map(|kind| EngineBinary {
                kind,
                installed: state.engines.binary_path(kind).exists(),
            })
            .collect(),
    }
}

#[tauri::command]
async fn engine_start(
    state: State<'_, AppState>,
    request: StartRequest,
) -> Result<EngineInfo, String> {
    state.engines.start(request).await
}

#[tauri::command]
async fn engine_list(state: State<'_, AppState>) -> Result<Vec<EngineInfo>, String> {
    Ok(state.engines.list().await)
}

#[tauri::command]
async fn engine_stop(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.engines.stop(&id).await
}

fn main() {
    let mut config = lite_browser::Config::from_env().expect("读取配置失败");
    if std::env::var_os("LITE_BROWSER_PORT").is_none() {
        config.port = DESKTOP_PORT;
    }
    let service_url = format!("http://{}:{}", config.host, config.port);
    let engines = Arc::new(EngineManager::new(
        engines::sidecar_dir(),
        config.data_dir.clone(),
    ));
    let (tx, rx) = oneshot::channel::<()>();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(AppState {
            engines: engines.clone(),
            service_url,
            shutdown: std::sync::Mutex::new(Some(tx)),
        })
        .invoke_handler(tauri::generate_handler![
            service_info,
            engine_start,
            engine_list,
            engine_stop,
            updater::check_update,
            updater::install_update,
            feedback::submit_product_feedback,
            feedback::check_feedback_receipt
        ])
        .setup(move |app| {
            tauri::async_runtime::spawn(async move {
                let shutdown = async {
                    let _ = rx.await;
                };
                if let Err(e) = lite_browser::serve(config, shutdown).await {
                    eprintln!("lite-browser 服务启动失败：{e}");
                }
            });
            exit_on_signal(app.handle().clone());
            autostart(app.handle().clone());
            // App 启动成功后记一次匿名 app_open；失败即忽略，不影响启动。
            analytics::app_open();
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("创建 Tauri 应用失败");

    app.run(move |handle, event| {
        if let RunEvent::Exit = event {
            let state = handle.state::<AppState>();
            if let Some(tx) = state.shutdown.lock().ok().and_then(|mut s| s.take()) {
                let _ = tx.send(());
            }
            let engines = engines.clone();
            tauri::async_runtime::block_on(async move { engines.stop_all().await });
        }
    });
}

/// `LITE_BROWSER_AUTOSTART` 填一组 StartRequest 的 JSON，App 启动后自动拉起这些档案，供脚本化验收和固定工作台使用。
fn autostart(handle: tauri::AppHandle) {
    let Ok(raw) = std::env::var("LITE_BROWSER_AUTOSTART") else {
        return;
    };
    let requests: Vec<StartRequest> = match serde_json::from_str(&raw) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("LITE_BROWSER_AUTOSTART 不是合法 JSON：{e}");
            return;
        }
    };
    tauri::async_runtime::spawn(async move {
        let state = handle.state::<AppState>();
        for req in requests {
            match state.engines.start(req).await {
                Ok(info) => eprintln!(
                    "autostart {}",
                    serde_json::to_string(&info).unwrap_or_default()
                ),
                Err(e) => eprintln!("autostart failed: {e}"),
            }
        }
    });
}

/// 收到 SIGTERM / SIGINT / SIGHUP 时走正常退出流程，让 RunEvent::Exit 回收内核进程。
#[cfg(unix)]
fn exit_on_signal(handle: tauri::AppHandle) {
    use tokio::signal::unix::{SignalKind, signal};
    tauri::async_runtime::spawn(async move {
        let (Ok(mut term), Ok(mut int), Ok(mut hup)) = (
            signal(SignalKind::terminate()),
            signal(SignalKind::interrupt()),
            signal(SignalKind::hangup()),
        ) else {
            return;
        };
        tokio::select! {
            _ = term.recv() => {}
            _ = int.recv() => {}
            _ = hup.recv() => {}
        }
        handle.exit(0);
    });
}

#[cfg(not(unix))]
fn exit_on_signal(_handle: tauri::AppHandle) {}
