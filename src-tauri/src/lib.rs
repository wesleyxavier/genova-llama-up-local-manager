pub mod app;
pub mod domain;
pub mod infra;

use app::commands::*;
use app::events::{InstanceStatus, TauriEventSink};
use app::instance_manager::InstanceManager;
use app::tray::{setup_tray, sync_tray_menu};
use infra::health_probe::HttpHealthProbe;
use infra::nvml_vram::NvmlVramProvider;
use infra::port_probe::TcpPortChecker;
use infra::storage::StoragePaths;
use std::fs::OpenOptions;
use std::sync::Arc;
use tauri::{Emitter, Manager, WindowEvent};
use tracing_subscriber::EnvFilter;

fn init_structured_logging(paths: &StoragePaths) {
    let _ = paths.ensure_dirs();
    if let Ok(file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&paths.app_log_file)
    {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(
                EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
            )
            .with_writer(file)
            .with_ansi(false)
            .try_init();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let paths = StoragePaths::resolve_default();
    init_structured_logging(&paths);
    tracing::info!("Iniciando Llama Server Manager");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(move |app| {
            let sink = Arc::new(TauriEventSink::new(app.handle().clone()));
            let mgr = InstanceManager::new(
                paths.clone(),
                Arc::new(NvmlVramProvider),
                Arc::new(TcpPortChecker),
                Arc::new(HttpHealthProbe::new()),
                sink,
            )
            .map_err(|e| std::io::Error::other(e.message))?;

            let initial_instances = tauri::async_runtime::block_on(mgr.list_instances());
            setup_tray(app.handle(), &initial_instances)?;
            app.manage(Arc::clone(&mgr));

            // Scan surviving processes from previous abrupt termination (FR-031)
            let mgr_scan = Arc::clone(&mgr);
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let orphans = mgr_scan.scan_orphans_on_startup().await;
                if !orphans.is_empty() {
                    tracing::warn!(count = orphans.len(), "Instâncias remanescentes detectadas");
                }
                sync_tray_menu(&app_handle, &mgr_scan.list_instances().await);
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app_handle = window.app_handle().clone();
                let mgr = app_handle.state::<Arc<InstanceManager>>().inner().clone();
                let (has_busy, minimize_to_tray) = tauri::async_runtime::block_on(async {
                    let instances = mgr.list_instances().await;
                    let settings = mgr.get_settings().await;
                    let busy = instances.iter().any(|i| {
                        matches!(
                            i.status,
                            InstanceStatus::Active
                                | InstanceStatus::Starting
                                | InstanceStatus::Restarting
                        )
                    });
                    (busy, settings.minimize_to_tray_on_close)
                });

                if has_busy {
                    api.prevent_close();
                    if minimize_to_tray {
                        let _ = window.hide();
                    } else {
                        let _ = app_handle.emit("app:confirm-close-requested", ());
                    }
                } else {
                    tauri::async_runtime::block_on(mgr.shutdown_all());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_build_info,
            list_profiles,
            create_profile,
            duplicate_profile,
            update_profile,
            delete_profile,
            restore_default_profile,
            preview_profile_command,
            list_instances,
            get_vram_status,
            start_instance,
            stop_instance,
            restart_instance,
            test_instance_health,
            erase_slot_kv_cache,
            skip_restart_backoff,
            toggle_auto_restart_pause,
            clear_instance_error,
            increase_context_and_restart,
            get_shell_history,
            clear_shell_history,
            export_shell_logs,
            list_alerts,
            acknowledge_alert,
            get_settings,
            update_settings,
            open_data_folder,
            clean_old_logs,
            export_backup_zip,
            import_backup_zip,
            get_orphan_instances,
            resolve_orphan_instance,
            hide_main_window,
            shutdown_and_quit,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Llama Server Manager");
}
