use crate::app::events::{InstanceState, OrphanInstanceInfo};
use crate::app::instance_manager::{InstanceManager, OrphanAction, VramStatusResponse};
use crate::app::local_api::LocalApiServer;
use crate::app::tray::{sync_tray_menu, sync_tray_menu_with_stats};
use crate::domain::config::{ApiError, ApiErrorCode, AppSettings};
use crate::domain::log_classifier::{AppAlert, ShellLine};
use crate::domain::memory_estimator::MemoryEstimate;
use crate::domain::profile::{CommandPreview, Profile, ProfileInput, ProfileRole};
use crate::infra::health_probe::{EraseSlotResult, HealthCheckResult};
use crate::infra::port_probe::PortOwnerInfo;
use crate::infra::storage::CleanLogsResult;
use serde::Serialize;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

#[derive(Debug, Clone, Serialize)]
pub struct AppBuildInfo {
    pub app_version: String,
    pub tauri_version: String,
    pub data_dir: String,
    pub config_warning: Option<String>,
}

#[tauri::command]
pub async fn get_build_info(
    mgr: State<'_, Arc<InstanceManager>>,
) -> Result<AppBuildInfo, ApiError> {
    let data_dir = mgr.data_dir_path().await.to_string_lossy().into_owned();
    let config_warning = mgr.take_config_warning().await;
    Ok(AppBuildInfo {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        tauri_version: tauri::VERSION.to_string(),
        data_dir,
        config_warning,
    })
}

#[tauri::command]
pub async fn list_profiles(mgr: State<'_, Arc<InstanceManager>>) -> Result<Vec<Profile>, ApiError> {
    Ok(mgr.list_profiles().await)
}

#[tauri::command]
pub async fn create_profile(
    mgr: State<'_, Arc<InstanceManager>>,
    app: AppHandle,
    input: ProfileInput,
) -> Result<Profile, ApiError> {
    let created = mgr.create_profile(input).await?;
    sync_tray_menu(&app, &mgr.list_instances().await);
    Ok(created)
}

#[tauri::command]
pub async fn duplicate_profile(
    mgr: State<'_, Arc<InstanceManager>>,
    app: AppHandle,
    source_id: String,
    new_name: String,
    new_port: u16,
) -> Result<Profile, ApiError> {
    let copy = mgr
        .duplicate_profile(&source_id, new_name, new_port)
        .await?;
    sync_tray_menu(&app, &mgr.list_instances().await);
    Ok(copy)
}

#[tauri::command]
pub async fn update_profile(
    mgr: State<'_, Arc<InstanceManager>>,
    app: AppHandle,
    id: String,
    input: ProfileInput,
) -> Result<Profile, ApiError> {
    let updated = mgr.update_profile(&id, input).await?;
    sync_tray_menu(&app, &mgr.list_instances().await);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_profile(
    mgr: State<'_, Arc<InstanceManager>>,
    app: AppHandle,
    id: String,
) -> Result<(), ApiError> {
    mgr.delete_profile(&id).await?;
    sync_tray_menu(&app, &mgr.list_instances().await);
    Ok(())
}

#[tauri::command]
pub async fn restore_default_profile(
    mgr: State<'_, Arc<InstanceManager>>,
    app: AppHandle,
) -> Result<Profile, ApiError> {
    let restored = mgr.restore_default_profile().await?;
    sync_tray_menu(&app, &mgr.list_instances().await);
    Ok(restored)
}

#[tauri::command]
pub fn preview_profile_command(
    mgr: State<'_, Arc<InstanceManager>>,
    profile: ProfileInput,
) -> CommandPreview {
    mgr.preview_profile_command(profile)
}

#[tauri::command]
pub async fn estimate_profile_memory(
    mgr: State<'_, Arc<InstanceManager>>,
    profile: ProfileInput,
) -> Result<MemoryEstimate, ApiError> {
    Ok(mgr.estimate_profile_memory(&profile).await)
}

#[tauri::command]
pub async fn inspect_port_owner(
    mgr: State<'_, Arc<InstanceManager>>,
    port: u16,
) -> Result<Option<PortOwnerInfo>, ApiError> {
    Ok(mgr.inspect_port_owner(port).await)
}

#[tauri::command]
pub async fn suggest_next_port(
    mgr: State<'_, Arc<InstanceManager>>,
    role: ProfileRole,
) -> Result<u16, ApiError> {
    Ok(mgr.suggest_next_port(role).await)
}

#[tauri::command]
pub async fn list_instances(
    mgr: State<'_, Arc<InstanceManager>>,
) -> Result<Vec<InstanceState>, ApiError> {
    Ok(mgr.list_instances().await)
}

#[tauri::command]
pub async fn get_vram_status(
    mgr: State<'_, Arc<InstanceManager>>,
    app: AppHandle,
) -> Result<VramStatusResponse, ApiError> {
    let status = mgr.get_vram_status().await;
    sync_tray_menu_with_stats(
        &app,
        &mgr.list_instances().await,
        status.vram.as_ref(),
        Some(&status.host_stats),
    );
    Ok(status)
}

#[tauri::command]
pub async fn start_instance(
    mgr: State<'_, Arc<InstanceManager>>,
    app: AppHandle,
    profile_id: String,
    force_replace_principal: Option<bool>,
) -> Result<InstanceState, ApiError> {
    let res = mgr
        .start_instance(&profile_id, force_replace_principal.unwrap_or(false))
        .await;
    sync_tray_menu(&app, &mgr.list_instances().await);
    res
}

#[tauri::command]
pub async fn stop_instance(
    mgr: State<'_, Arc<InstanceManager>>,
    app: AppHandle,
    profile_id: String,
) -> Result<InstanceState, ApiError> {
    let res = mgr.stop_instance(&profile_id).await;
    sync_tray_menu(&app, &mgr.list_instances().await);
    res
}

#[tauri::command]
pub async fn restart_instance(
    mgr: State<'_, Arc<InstanceManager>>,
    app: AppHandle,
    profile_id: String,
) -> Result<InstanceState, ApiError> {
    let res = mgr.restart_instance(&profile_id).await;
    sync_tray_menu(&app, &mgr.list_instances().await);
    res
}

#[tauri::command]
pub async fn test_instance_health(
    mgr: State<'_, Arc<InstanceManager>>,
    profile_id: String,
) -> Result<HealthCheckResult, ApiError> {
    mgr.test_instance_health(&profile_id).await
}

#[tauri::command]
pub async fn erase_slot_kv_cache(
    mgr: State<'_, Arc<InstanceManager>>,
    profile_id: String,
    slot_id: Option<u16>,
) -> Result<EraseSlotResult, ApiError> {
    mgr.erase_slot_kv_cache(&profile_id, slot_id).await
}

#[tauri::command]
pub async fn skip_restart_backoff(
    mgr: State<'_, Arc<InstanceManager>>,
    profile_id: String,
) -> Result<InstanceState, ApiError> {
    mgr.skip_restart_backoff(&profile_id).await
}

#[tauri::command]
pub async fn toggle_auto_restart_pause(
    mgr: State<'_, Arc<InstanceManager>>,
    profile_id: String,
    paused: bool,
) -> Result<InstanceState, ApiError> {
    mgr.toggle_auto_restart_pause(&profile_id, paused).await
}

#[tauri::command]
pub async fn clear_instance_error(
    mgr: State<'_, Arc<InstanceManager>>,
    app: AppHandle,
    profile_id: String,
    retry_now: Option<bool>,
) -> Result<InstanceState, ApiError> {
    let res = mgr
        .clear_instance_error(&profile_id, retry_now.unwrap_or(false))
        .await;
    sync_tray_menu(&app, &mgr.list_instances().await);
    res
}

#[tauri::command]
pub async fn increase_context_and_restart(
    mgr: State<'_, Arc<InstanceManager>>,
    app: AppHandle,
    profile_id: String,
    new_context_size: u32,
) -> Result<InstanceState, ApiError> {
    let res = mgr
        .increase_context_and_restart(&profile_id, new_context_size)
        .await;
    sync_tray_menu(&app, &mgr.list_instances().await);
    res
}

#[tauri::command]
pub async fn get_shell_history(
    mgr: State<'_, Arc<InstanceManager>>,
    profile_id: String,
    limit: Option<usize>,
) -> Result<Vec<ShellLine>, ApiError> {
    Ok(mgr.get_shell_history(&profile_id, limit).await)
}

#[tauri::command]
pub async fn clear_shell_history(
    mgr: State<'_, Arc<InstanceManager>>,
    profile_id: String,
) -> Result<(), ApiError> {
    mgr.clear_shell_history(&profile_id).await
}

#[tauri::command]
pub async fn export_shell_logs(
    mgr: State<'_, Arc<InstanceManager>>,
    profile_id: String,
    target_path: String,
) -> Result<(), ApiError> {
    mgr.export_shell_logs(&profile_id, PathBuf::from(target_path).as_path())
        .await
}

#[tauri::command]
pub async fn list_alerts(mgr: State<'_, Arc<InstanceManager>>) -> Result<Vec<AppAlert>, ApiError> {
    Ok(mgr.list_alerts().await)
}

#[tauri::command]
pub async fn acknowledge_alert(
    mgr: State<'_, Arc<InstanceManager>>,
    alert_id: String,
) -> Result<(), ApiError> {
    mgr.acknowledge_alert(&alert_id).await;
    Ok(())
}

#[tauri::command]
pub async fn get_settings(mgr: State<'_, Arc<InstanceManager>>) -> Result<AppSettings, ApiError> {
    Ok(mgr.get_settings().await)
}

pub async fn apply_settings_with_local_api(
    mgr: &InstanceManager,
    local_api: &LocalApiServer,
    settings: AppSettings,
) -> Result<AppSettings, ApiError> {
    let previous = mgr.get_settings().await;
    settings.validate()?;
    local_api
        .reload(settings.local_api_enabled, settings.local_api_port)
        .await?;
    match mgr.update_settings(settings).await {
        Ok(saved) => Ok(saved),
        Err(err) => {
            let _ = local_api
                .reload(previous.local_api_enabled, previous.local_api_port)
                .await;
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn update_settings(
    mgr: State<'_, Arc<InstanceManager>>,
    local_api: State<'_, Arc<LocalApiServer>>,
    settings: AppSettings,
) -> Result<AppSettings, ApiError> {
    apply_settings_with_local_api(&mgr, &local_api, settings).await
}

#[tauri::command]
pub async fn open_data_folder(mgr: State<'_, Arc<InstanceManager>>) -> Result<(), ApiError> {
    let dir = mgr.data_dir_path().await;
    Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map_err(|e| {
            ApiError::new(
                ApiErrorCode::StorageError,
                format!(
                    "Não foi possível abrir o Explorer em '{}': {e}",
                    dir.display()
                ),
            )
        })?;
    Ok(())
}

#[tauri::command]
pub async fn clean_old_logs(
    mgr: State<'_, Arc<InstanceManager>>,
) -> Result<CleanLogsResult, ApiError> {
    mgr.clean_old_logs().await
}

#[tauri::command]
pub async fn export_backup_zip(
    mgr: State<'_, Arc<InstanceManager>>,
    target_path: String,
) -> Result<(), ApiError> {
    mgr.export_backup_zip(PathBuf::from(target_path).as_path())
        .await
}

#[tauri::command]
pub async fn import_backup_zip(
    mgr: State<'_, Arc<InstanceManager>>,
    app: AppHandle,
    source_path: String,
) -> Result<usize, ApiError> {
    let count = mgr
        .import_backup_zip(PathBuf::from(source_path).as_path())
        .await?;
    sync_tray_menu(&app, &mgr.list_instances().await);
    Ok(count)
}

#[tauri::command]
pub async fn get_orphan_instances(
    mgr: State<'_, Arc<InstanceManager>>,
) -> Result<Vec<OrphanInstanceInfo>, ApiError> {
    Ok(mgr.get_orphan_instances().await)
}

#[tauri::command]
pub async fn resolve_orphan_instance(
    mgr: State<'_, Arc<InstanceManager>>,
    app: AppHandle,
    profile_id: String,
    action: OrphanAction,
) -> Result<InstanceState, ApiError> {
    let res = mgr.resolve_orphan_instance(&profile_id, action).await?;
    sync_tray_menu(&app, &mgr.list_instances().await);
    Ok(res)
}

#[tauri::command]
pub async fn hide_main_window(app: AppHandle) -> Result<(), ApiError> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
    Ok(())
}

#[tauri::command]
pub async fn shutdown_and_quit(
    mgr: State<'_, Arc<InstanceManager>>,
    local_api: State<'_, Arc<LocalApiServer>>,
    app: AppHandle,
) -> Result<(), ApiError> {
    local_api.stop().await;
    mgr.shutdown_all().await;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::events::{
        EventSink, OrphanInstanceInfo, TelemetryUpdatedPayload, VramUpdatedPayload,
    };
    use crate::domain::log_classifier::{AppAlert, ShellLine};
    use crate::domain::vram::{VramProvider, VramSnapshot};
    use crate::infra::health_probe::HttpHealthProbe;
    use crate::infra::port_probe::TcpPortChecker;
    use crate::infra::storage::StoragePaths;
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

    fn free_port() -> u16 {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.local_addr().unwrap().port()
    }

    #[tokio::test]
    async fn update_settings_reloads_local_api_and_handles_occupied_port() {
        let dir = TempDir::new().unwrap();
        let mgr = InstanceManager::new(
            StoragePaths::from_base_dir(dir.path().join("appdata")),
            Arc::new(DummyVram),
            Arc::new(TcpPortChecker),
            Arc::new(HttpHealthProbe::new()),
            Arc::new(NoopSink),
        )
        .unwrap();
        let local_api = LocalApiServer::new(Arc::clone(&mgr));

        let port1 = free_port();
        let mut settings = mgr.get_settings().await;
        settings.local_api_enabled = true;
        settings.local_api_port = port1;

        let saved = apply_settings_with_local_api(&mgr, &local_api, settings.clone())
            .await
            .unwrap();
        assert!(saved.local_api_enabled);
        assert_eq!(saved.local_api_port, port1);
        assert_eq!(local_api.bound_addr().await.unwrap().port(), port1);

        let occupied = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let blocked_port = occupied.local_addr().unwrap().port();
        let mut bad_settings = saved.clone();
        bad_settings.local_api_port = blocked_port;

        let err = apply_settings_with_local_api(&mgr, &local_api, bad_settings)
            .await
            .unwrap_err();
        assert_eq!(err.code, ApiErrorCode::LocalApiBindFailed);
        assert_eq!(mgr.get_settings().await.local_api_port, port1);
        assert_eq!(local_api.bound_addr().await.unwrap().port(), port1);

        let mut disable_settings = saved;
        disable_settings.local_api_enabled = false;
        let disabled = apply_settings_with_local_api(&mgr, &local_api, disable_settings)
            .await
            .unwrap();
        assert!(!disabled.local_api_enabled);
        assert!(!local_api.is_running().await);
    }
}
