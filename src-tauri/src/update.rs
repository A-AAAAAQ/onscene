//! 새 버전 확인과 설치. GitHub Releases의 latest.json을 봐요.

use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
}

async fn find(app: &AppHandle) -> Option<tauri_plugin_updater::Update> {
    app.updater().ok()?.check().await.ok().flatten()
}

/// 켜고 1분 뒤, 그 뒤로 6시간마다 확인. 실패하면 조용히 넘어가요.
pub fn spawn_watch(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(60)).await;
        loop {
            if let Some(u) = find(&app).await {
                let _ = app.emit("update", UpdateInfo { version: u.version.clone(), notes: u.body.clone() });
            }
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    let up = app.updater().map_err(|e| e.to_string())?;
    let u = up.check().await.map_err(|_| "업데이트 서버에 연결하지 못했어요".to_string())?;
    Ok(u.map(|u| UpdateInfo { version: u.version.clone(), notes: u.body.clone() }))
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let u = find(&app).await.ok_or("설치할 새 버전이 없어요")?;
    u.download_and_install(|_, _| {}, || {}).await.map_err(|e| format!("업데이트 실패: {e}"))?;
    app.restart();
}
