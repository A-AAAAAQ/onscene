use crate::{show_main_window, Shared};
use onscene_core::model::{ChannelStatus, Snapshot};
use std::sync::Arc;
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

const IDLE: &[u8] = include_bytes!("../icons/tray-idle.png");
const LIVE: &[u8] = include_bytes!("../icons/tray-live.png");
const ERROR: &[u8] = include_bytes!("../icons/tray-error.png");

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "ON SCENE 열기", true, None::<&str>)?;
    let check = MenuItem::with_id(app, "check", "지금 확인", true, None::<&str>)?;
    let test = MenuItem::with_id(app, "test", "테스트 알림", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "종료", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &check, &test, &sep, &quit])?;

    TrayIconBuilder::with_id("main")
        .icon(Image::from_bytes(IDLE)?)
        .tooltip("ON SCENE")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" => show_main_window(app),
            "check" => app.state::<Arc<Shared>>().wake.notify_one(),
            "test" => {
                let ev = app.state::<Arc<Shared>>().engine.lock().unwrap().test_event(chrono::Utc::now());
                crate::popup::alert(app, &ev);
            }
            "quit" => {
                let sh = app.state::<Arc<Shared>>();
                let e = sh.engine.lock().unwrap();
                crate::store::save(&sh.paths, &e.settings, &e.state);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// 트레이 아이콘과 툴팁을 지금 상태에 맞춰요.
pub fn refresh(app: &AppHandle, s: &Snapshot) {
    let Some(tray) = app.tray_by_id("main") else { return };
    let on: Vec<&str> = s
        .channels
        .iter()
        .filter(|c| matches!(c.status, ChannelStatus::Live | ChannelStatus::Premiere))
        .map(|c| c.name.as_str())
        .collect();
    let failed = s.channels.iter().any(|c| c.status == ChannelStatus::Error);
    let (icon, tip) = if !on.is_empty() {
        (LIVE, format!("ON SCENE · {} 방송 중", on.join(", ")))
    } else if failed {
        (ERROR, "ON SCENE · 확인에 실패한 채널이 있어요".to_string())
    } else {
        (IDLE, format!("ON SCENE · 채널 {}개 지켜보는 중", s.channels.iter().filter(|c| c.enabled).count()))
    };
    if let Ok(img) = Image::from_bytes(icon) {
        let _ = tray.set_icon(Some(img));
    }
    let _ = tray.set_tooltip(Some(tip));
}
