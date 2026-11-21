use crate::app::events::{InstanceState, InstanceStatus};
use crate::app::instance_manager::InstanceManager;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub struct TrayState(pub TrayIcon);

pub fn setup_tray(app: &AppHandle, initial_instances: &[InstanceState]) -> tauri::Result<()> {
    let menu = build_tray_menu(app, initial_instances)?;
    let icon = app.default_window_icon().cloned();

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip("Llama Server Manager — Local-First")
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .on_menu_event(|app_handle, event| {
            let id = event.id.as_ref().to_string();
            if id == "show" {
                show_main_window(app_handle);
            } else if id == "quit" {
                let app_clone = app_handle.clone();
                tauri::async_runtime::spawn(async move {
                    let mgr = app_clone.state::<Arc<InstanceManager>>();
                    mgr.shutdown_all().await;
                    app_clone.exit(0);
                });
            } else if let Some(profile_id) = id.strip_prefix("start:") {
                let pid = profile_id.to_string();
                let app_clone = app_handle.clone();
                tauri::async_runtime::spawn(async move {
                    let mgr = app_clone.state::<Arc<InstanceManager>>();
                    let _ = mgr.start_instance(&pid).await;
                    sync_tray_menu(&app_clone, &mgr.list_instances().await);
                });
            } else if let Some(profile_id) = id.strip_prefix("stop:") {
                let pid = profile_id.to_string();
                let app_clone = app_handle.clone();
                tauri::async_runtime::spawn(async move {
                    let mgr = app_clone.state::<Arc<InstanceManager>>();
                    let _ = mgr.stop_instance(&pid).await;
                    sync_tray_menu(&app_clone, &mgr.list_instances().await);
                });
            }
        });

    if let Some(ico) = icon {
        builder = builder.icon(ico);
    }

    let tray = builder.build(app)?;
    app.manage(TrayState(tray));
    Ok(())
}

pub fn sync_tray_menu(app: &AppHandle, instances: &[InstanceState]) {
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };
    if let Ok(menu) = build_tray_menu(app, instances) {
        let _ = state.0.set_menu(Some(menu));
    }
    let active_count = instances
        .iter()
        .filter(|i| i.status == InstanceStatus::Active)
        .count();
    let _ = state.0.set_tooltip(Some(format!(
        "Llama Server Manager — {active_count} instância(s) ativa(s)"
    )));
}

fn build_tray_menu(
    app: &AppHandle,
    instances: &[InstanceState],
) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    let show_item = MenuItem::with_id(
        app,
        "show",
        "Abrir Llama Server Manager",
        true,
        None::<&str>,
    )?;
    menu.append(&show_item)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;

    for inst in instances {
        let (label, action_id) = match inst.status {
            InstanceStatus::Active => (
                format!("● {} (:{}) — Parar", inst.profile_name, inst.port),
                format!("stop:{}", inst.profile_id),
            ),
            InstanceStatus::Starting | InstanceStatus::Restarting => (
                format!("◌ {} (:{}) — Parar", inst.profile_name, inst.port),
                format!("stop:{}", inst.profile_id),
            ),
            InstanceStatus::Stopped | InstanceStatus::Error | InstanceStatus::Stopping => (
                format!("○ {} (:{}) — Ativar", inst.profile_name, inst.port),
                format!("start:{}", inst.profile_id),
            ),
        };
        let item = MenuItem::with_id(app, action_id, label, true, None::<&str>)?;
        menu.append(&item)?;
    }

    menu.append(&PredefinedMenuItem::separator(app)?)?;
    let quit_item = MenuItem::with_id(app, "quit", "Encerrar Tudo e Sair", true, None::<&str>)?;
    menu.append(&quit_item)?;
    Ok(menu)
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}
