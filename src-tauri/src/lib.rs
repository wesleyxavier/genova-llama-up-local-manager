pub mod app;
pub mod domain;
pub mod infra;

use app::commands::*;
use app::events::{InstanceStatus, TauriEventSink};
use app::instance_manager::InstanceManager;
use app::local_api::LocalApiServer;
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

async fn start_local_api_if_enabled(mgr: &InstanceManager, local_api: &LocalApiServer) {
    let settings = mgr.get_settings().await;
    if settings.local_api_enabled {
        if let Err(err) = local_api.start(settings.local_api_port).await {
            tracing::error!(
                port = settings.local_api_port,
                code = ?err.code,
                error = %err.message,
                "Falha ao iniciar API local no startup"
            );
        }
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
        .plugin(tauri_plugin_window_state::Builder::default().build())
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

            let local_api = Arc::new(LocalApiServer::new(Arc::clone(&mgr)));
            tauri::async_runtime::block_on(start_local_api_if_enabled(&mgr, &local_api));

            let initial_instances = tauri::async_runtime::block_on(mgr.list_instances());
            setup_tray(app.handle(), &initial_instances)?;
            app.manage(Arc::clone(&mgr));
            app.manage(Arc::clone(&local_api));

            // Scan surviving processes from previous abrupt termination (FR-031)
            // and auto-start profiles configured with start_with_app
            let mgr_scan = Arc::clone(&mgr);
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let orphans = mgr_scan.scan_orphans_on_startup().await;
                if !orphans.is_empty() {
                    tracing::warn!(count = orphans.len(), "Instâncias remanescentes detectadas");
                }
                mgr_scan.start_autostart_profiles().await;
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
                    let local_api = app_handle.state::<Arc<LocalApiServer>>().inner().clone();
                    tauri::async_runtime::block_on(async {
                        local_api.stop().await;
                        mgr.shutdown_all().await;
                    });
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
            estimate_profile_memory,
            inspect_port_owner,
            suggest_next_port,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::events::{
        EventSink, InstanceState, OrphanInstanceInfo, TelemetryUpdatedPayload, VramUpdatedPayload,
    };
    use crate::domain::config::ApiError;
    use crate::domain::log_classifier::{AppAlert, ShellLine};
    use crate::domain::vram::{VramProvider, VramSnapshot};
    use std::net::TcpListener;
    use tempfile::TempDir;

    struct DummyVram;
    impl VramProvider for DummyVram {
        fn read_vram(&self) -> Result<VramSnapshot, ApiError> {
            Ok(VramSnapshot {
                gpu_name: "Dummy".into(),
                total_bytes: 12 * 1024 * 1024 * 1024,
                used_bytes: 2 * 1024 * 1024 * 1024,
                free_bytes: 10 * 1024 * 1024 * 1024,
                gpu_temperature_c: None,
                driver_version: None,
            })
        }
    }

    struct NoopSink;
    impl EventSink for NoopSink {
        fn emit_instance_state(&self, _state: &InstanceState) {}
        fn emit_shell_line(&self, _line: &ShellLine) {}
        fn emit_alert(&self, _alert: &AppAlert) {}
        fn emit_vram_updated(&self, _payload: &VramUpdatedPayload) {}
        fn emit_telemetry_updated(&self, _payload: &TelemetryUpdatedPayload) {}
        fn emit_orphans_found(&self, _orphans: &[OrphanInstanceInfo]) {}
        fn notify_if_window_hidden(&self, _title: &str, _body: &str) {}
    }

    fn make_mgr(dir: &TempDir) -> Arc<InstanceManager> {
        InstanceManager::new(
            StoragePaths::from_base_dir(dir.path().join("appdata")),
            Arc::new(DummyVram),
            Arc::new(TcpPortChecker),
            Arc::new(HttpHealthProbe::new()),
            Arc::new(NoopSink),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn startup_local_api_respects_enabled_flag_and_ignores_bind_failure() {
        let dir = TempDir::new().unwrap();
        let mgr = make_mgr(&dir);
        let api_disabled = LocalApiServer::new(Arc::clone(&mgr));
        start_local_api_if_enabled(&mgr, &api_disabled).await;
        assert!(!api_disabled.is_running().await);

        let occupied = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let blocked_port = occupied.local_addr().unwrap().port();
        let mut settings = mgr.get_settings().await;
        settings.local_api_enabled = true;
        settings.local_api_port = blocked_port;
        mgr.update_settings(settings.clone()).await.unwrap();

        let api_blocked = LocalApiServer::new(Arc::clone(&mgr));
        start_local_api_if_enabled(&mgr, &api_blocked).await;
        assert!(!api_blocked.is_running().await);

        drop(occupied);
        let free_listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let free_port = free_listener.local_addr().unwrap().port();
        drop(free_listener);
        settings.local_api_port = free_port;
        mgr.update_settings(settings).await.unwrap();

        let api_enabled = LocalApiServer::new(Arc::clone(&mgr));
        start_local_api_if_enabled(&mgr, &api_enabled).await;
        assert_eq!(api_enabled.bound_addr().await.unwrap().port(), free_port);
        api_enabled.stop().await;
    }
}
