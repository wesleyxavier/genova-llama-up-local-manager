use crate::app::events::{InstanceState, InstanceStatus};
use crate::app::instance_manager::InstanceManager;
use crate::domain::vram::{HostSystemStats, VramSnapshot};
use crate::infra::nvml_vram::read_host_system_stats;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub struct TrayState(pub TrayIcon);

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

pub fn format_tray_vram_line(vram: Option<&VramSnapshot>) -> String {
    match vram {
        Some(v) => format!(
            "VRAM: {:.1} / {:.1} GB",
            v.used_bytes as f64 / GIB,
            v.total_bytes as f64 / GIB
        ),
        None => "VRAM: indisponível".to_string(),
    }
}

pub fn format_tray_ram_line(host_stats: Option<&HostSystemStats>) -> String {
    match host_stats {
        Some(h) => format!(
            "RAM: {:.1} / {:.1} GB",
            h.sys_ram_used_bytes as f64 / GIB,
            h.sys_ram_total_bytes as f64 / GIB
        ),
        None => "RAM: indisponível".to_string(),
    }
}

pub fn format_tray_tooltip(
    instances: &[InstanceState],
    vram: Option<&VramSnapshot>,
    host_stats: Option<&HostSystemStats>,
) -> String {
    let active_count = instances
        .iter()
        .filter(|i| i.status == InstanceStatus::Active)
        .count();
    let vram_line = format_tray_vram_line(vram);
    let ram_line = format_tray_ram_line(host_stats);
    format!("Llama Server Manager — {active_count} ativa(s)\n{vram_line}\n{ram_line}")
}

pub fn format_instance_menu_item(inst: &InstanceState) -> (String, String) {
    match inst.status {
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
    }
}

pub fn setup_tray(app: &AppHandle, initial_instances: &[InstanceState]) -> tauri::Result<()> {
    let host_stats = read_host_system_stats();
    let menu = build_tray_menu(app, initial_instances, None, Some(&host_stats))?;
    let icon = app.default_window_icon().cloned();

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip(format_tray_tooltip(
            initial_instances,
            None,
            Some(&host_stats),
        ))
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
                    let _ = mgr.start_instance(&pid, true).await;
                    let (vram, host_stats) = mgr.cached_memory_summary().await;
                    sync_tray_menu_with_stats(
                        &app_clone,
                        &mgr.list_instances().await,
                        vram.as_ref(),
                        host_stats.as_ref(),
                    );
                });
            } else if let Some(profile_id) = id.strip_prefix("stop:") {
                let pid = profile_id.to_string();
                let app_clone = app_handle.clone();
                tauri::async_runtime::spawn(async move {
                    let mgr = app_clone.state::<Arc<InstanceManager>>();
                    let _ = mgr.stop_instance(&pid).await;
                    let (vram, host_stats) = mgr.cached_memory_summary().await;
                    sync_tray_menu_with_stats(
                        &app_clone,
                        &mgr.list_instances().await,
                        vram.as_ref(),
                        host_stats.as_ref(),
                    );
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
    let (cached_vram, cached_host) = app
        .try_state::<Arc<InstanceManager>>()
        .map(|mgr| mgr.cached_memory_summary_nonblocking())
        .unwrap_or((None, None));
    let fallback_vram =
        cached_vram.or_else(|| instances.iter().find_map(|inst| inst.vram_snapshot.clone()));
    let fallback_host = cached_host.unwrap_or_else(read_host_system_stats);
    sync_tray_menu_with_stats(app, instances, fallback_vram.as_ref(), Some(&fallback_host));
}

pub fn sync_tray_menu_with_stats(
    app: &AppHandle,
    instances: &[InstanceState],
    vram: Option<&VramSnapshot>,
    host_stats: Option<&HostSystemStats>,
) {
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };
    if let Ok(menu) = build_tray_menu(app, instances, vram, host_stats) {
        let _ = state.0.set_menu(Some(menu));
    }
    let _ = state
        .0
        .set_tooltip(Some(format_tray_tooltip(instances, vram, host_stats)));
}

fn build_tray_menu(
    app: &AppHandle,
    instances: &[InstanceState],
    vram: Option<&VramSnapshot>,
    host_stats: Option<&HostSystemStats>,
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

    let vram_item = MenuItem::with_id(
        app,
        "mem_vram",
        format_tray_vram_line(vram),
        false,
        None::<&str>,
    )?;
    let ram_item = MenuItem::with_id(
        app,
        "mem_ram",
        format_tray_ram_line(host_stats),
        false,
        None::<&str>,
    )?;
    menu.append(&vram_item)?;
    menu.append(&ram_item)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;

    // Lista plana de perfis sem agrupar por função
    for inst in instances {
        let (label, action_id) = format_instance_menu_item(inst);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::profile::{ProcessingMode, ProfileRole};

    fn sample_state(
        id: &str,
        name: &str,
        role: ProfileRole,
        port: u16,
        status: InstanceStatus,
    ) -> InstanceState {
        InstanceState {
            profile_id: id.into(),
            profile_name: name.into(),
            role,
            slug: id.into(),
            processing_mode: ProcessingMode::Gpu,
            port,
            context_size: 4096,
            status,
            activated_at_utc: None,
            activated_at_epoch_ms: None,
            restart_attempt: 0,
            max_restart_attempts: 5,
            last_exit_code: None,
            last_error: None,
            pid: None,
            model_size_bytes: None,
            vram_snapshot: None,
            reattached: false,
            auto_restart_paused: false,
            telemetry: None,
            memory_warning: None,
            external_port_owner: None,
            ram_used_bytes: None,
            vram_used_bytes: None,
        }
    }

    #[test]
    fn tooltip_and_memory_lines_separate_vram_and_ram() {
        let gib = 1024 * 1024 * 1024;
        let vram = VramSnapshot {
            gpu_name: "RTX 3060".into(),
            total_bytes: 12 * gib,
            used_bytes: 6 * gib,
            free_bytes: 6 * gib,
            gpu_temperature_c: None,
            driver_version: None,
        };
        let host = HostSystemStats {
            sys_ram_used_bytes: 16 * gib,
            sys_ram_free_bytes: 48 * gib,
            sys_ram_total_bytes: 64 * gib,
            cpu_logical_cores: 16,
        };
        let instances = vec![
            sample_state(
                "p1",
                "Gemma 4",
                ProfileRole::Principal,
                11435,
                InstanceStatus::Active,
            ),
            sample_state(
                "a1",
                "Julia",
                ProfileRole::Auxiliary,
                11436,
                InstanceStatus::Stopped,
            ),
        ];

        let tooltip = format_tray_tooltip(&instances, Some(&vram), Some(&host));
        let lines: Vec<&str> = tooltip.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].contains("1 ativa(s)"));
        assert!(lines[1].starts_with("VRAM: 6.0 / 12.0 GB"));
        assert!(lines[2].starts_with("RAM: 16.0 / 64.0 GB"));
    }

    #[test]
    fn flat_menu_items_preserve_profile_order_without_role_headers() {
        let instances = vec![
            sample_state(
                "p1",
                "Gemma 4",
                ProfileRole::Principal,
                11435,
                InstanceStatus::Active,
            ),
            sample_state(
                "e1",
                "Embed",
                ProfileRole::Embedding,
                11437,
                InstanceStatus::Stopped,
            ),
            sample_state(
                "a1",
                "Julia",
                ProfileRole::Auxiliary,
                11436,
                InstanceStatus::Restarting,
            ),
        ];
        let items: Vec<(String, String)> =
            instances.iter().map(format_instance_menu_item).collect();
        assert_eq!(
            items[0],
            ("● Gemma 4 (:11435) — Parar".into(), "stop:p1".into())
        );
        assert_eq!(
            items[1],
            ("○ Embed (:11437) — Ativar".into(), "start:e1".into())
        );
        assert_eq!(
            items[2],
            ("◌ Julia (:11436) — Parar".into(), "stop:a1".into())
        );
    }
}
