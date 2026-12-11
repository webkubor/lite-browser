//! 自动更新：每次都现查配置的 manifest；安装前校验版本没变，进度经 `update-progress` 事件发给前端。

use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::Emitter;
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize)]
pub struct UpdatePreview {
    version: String,
    notes: Option<String>,
}

/// 返回 None 表示已是最新；网络失败返回错误，由前端决定是否提示。
#[tauri::command]
pub async fn check_update<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<Option<UpdatePreview>, String> {
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    updater
        .check()
        .await
        .map(|update| {
            update.map(|u| UpdatePreview {
                version: u.version,
                notes: u.body,
            })
        })
        .map_err(|e| e.to_string())
}

/// 用户确认后安装最新版，装完自动重启。expected_version 防止弹窗与安装之间 manifest 变化。
#[tauri::command]
pub async fn install_update(app: tauri::AppHandle, expected_version: String) -> Result<(), String> {
    // 同一时刻只允许一个安装流程，重复点击直接拒绝。
    static INSTALL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let guard = INSTALL.try_lock().map_err(|_| "install_busy".to_string())?;
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;
    let update = updater
        .check()
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "version_changed".to_string())?;
    let version = update.version.clone();
    if version != expected_version {
        return Err("version_changed".to_string());
    }
    let _ = app.emit(
        "update-progress",
        serde_json::json!({ "phase": "downloading", "version": version }),
    );
    let mut downloaded = 0usize;
    let mut last_report = Instant::now();
    update
        .download_and_install(
            |chunk, total| {
                downloaded += chunk;
                // 节流：150ms 或下载完成时才发事件，避免刷屏。
                if last_report.elapsed() < Duration::from_millis(150)
                    && total != Some(downloaded as u64)
                {
                    return;
                }
                last_report = Instant::now();
                let _ = app.emit(
                    "update-progress",
                    serde_json::json!({
                        "phase": "downloading",
                        "version": version,
                        "downloaded": downloaded,
                        "total": total,
                    }),
                );
            },
            || {
                let _ = app.emit(
                    "update-progress",
                    serde_json::json!({ "phase": "installing", "version": version }),
                );
            },
        )
        .await
        .map_err(|e| e.to_string())?;
    let _ = app.emit(
        "update-progress",
        serde_json::json!({ "phase": "installed", "version": version }),
    );
    // 留两秒让前端显示「安装完成」，guard 移进后台任务保持互斥直到重启。
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let _guard = guard;
        tokio::time::sleep(Duration::from_secs(2)).await;
        handle.restart();
    });
    Ok(())
}
