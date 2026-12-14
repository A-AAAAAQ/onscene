//! 화면 오른쪽 아래에 뜨는 알림 창. 카드 여러 장을 한 창 안에 쌓아서 보여줘요.
//! 창 크기는 카드 높이에 맞춰 popup.html이 알려줘요.

use crate::Shared;
use onscene_core::model::AlertEvent;
use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

const WIDTH: f64 = 392.0;
const MARGIN: f64 = 12.0;

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, "popup", WebviewUrl::App("popup.html".into()))
        .title("ON SCENE 알림")
        .inner_size(WIDTH, 10.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .visible(false)
        .build()?;
    Ok(())
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct AlertPayload<'a> {
    event: &'a AlertEvent,
    popup_seconds: u64,
    sound: bool,
}

/// 지금 전체화면 앱(게임, 영상, 발표)이 화면을 쓰고 있는지
#[cfg(windows)]
pub fn screen_busy() -> bool {
    use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN};
    let mut st = 0;
    let ok = unsafe { SHQueryUserNotificationState(&mut st) } >= 0;
    ok && matches!(st, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
}

#[cfg(not(windows))]
pub fn screen_busy() -> bool {
    false
}

/// 알림을 띄우거나, 전체화면 중이면 미뤄둬요. 테스트 알림은 항상 바로 띄워요.
pub fn alert(app: &AppHandle, ev: &AlertEvent) {
    let defer = app.state::<Arc<Shared>>().engine.lock().unwrap().settings.defer_fullscreen;
    if defer && ev.kind != onscene_core::model::AlertKind::Test && screen_busy() {
        app.state::<Arc<Shared>>().deferred.lock().unwrap().push(ev.clone());
        return;
    }
    show_now(app, ev);
}

/// 미뤄둔 알림이 있으면 전체화면이 끝났는지 확인해서 띄워요.
pub fn spawn_deferred_watch(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            let sh = app.state::<Arc<Shared>>();
            if sh.deferred.lock().unwrap().is_empty() || screen_busy() {
                continue;
            }
            let list: Vec<AlertEvent> = std::mem::take(&mut *sh.deferred.lock().unwrap());
            for ev in &list {
                show_now(&app, ev);
            }
        }
    });
}

fn show_now(app: &AppHandle, ev: &AlertEvent) {
    let (popup_seconds, sound) = {
        let sh = app.state::<Arc<Shared>>();
        let e = sh.engine.lock().unwrap();
        (e.settings.popup_seconds, e.settings.sound)
    };
    if sound {
        play_chime();
    }
    let _ = app.emit_to("popup", "alert", AlertPayload { event: ev, popup_seconds, sound });
}

const CHIME: &[u8] = include_bytes!("../sounds/chime.wav");

#[cfg(windows)]
fn play_chime() {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    // SND_MEMORY는 소리가 끝날 때까지 메모리가 살아 있어야 해서 정적 데이터를 넘겨요
    unsafe {
        PlaySoundW(CHIME.as_ptr() as *const u16, std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}

#[cfg(not(windows))]
fn play_chime() {
    let _ = CHIME;
}

pub fn toast<T: Serialize>(app: &AppHandle, kind: &str, data: &T) {
    let payload = serde_json::json!({ "kind": kind, "data": data });
    let _ = app.emit_to("popup", "toast", payload);
}

/// 카드 높이(논리 px)에 맞춰 창 크기와 위치를 정해요. 0이면 숨겨요.
#[tauri::command]
pub fn popup_layout(app: AppHandle, height: f64) -> Result<(), String> {
    let w = app.get_webview_window("popup").ok_or("no popup")?;
    if height <= 0.0 {
        return w.hide().map_err(|e| e.to_string());
    }
    let mon = w
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| w.current_monitor().ok().flatten())
        .ok_or("no monitor")?;
    let scale = mon.scale_factor();
    let area = mon.work_area();
    w.set_size(LogicalSize::new(WIDTH, height)).map_err(|e| e.to_string())?;
    let x = area.position.x as f64 + area.size.width as f64 - (WIDTH + MARGIN) * scale;
    let y = area.position.y as f64 + area.size.height as f64 - (height + MARGIN) * scale;
    w.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32)).map_err(|e| e.to_string())?;
    if !w.is_visible().unwrap_or(false) {
        w.show().map_err(|e| e.to_string())?;
    }
    let _ = w.set_always_on_top(true);
    Ok(())
}

#[tauri::command]
pub fn popup_hide(app: AppHandle) {
    if let Some(w) = app.get_webview_window("popup") {
        let _ = w.hide();
    }
}

/// 카드를 눌렀을 때: 유튜브 열기
#[tauri::command]
pub fn popup_open(url: String) -> Result<(), String> {
    if !(url.starts_with("https://www.youtube.com/") || url.starts_with("https://youtube.com/")) {
        return Err("유튜브 주소만 열 수 있어요".into());
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
}
