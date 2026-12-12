use crate::domain::log_classifier::{AppAlert, ShellLine};
use crate::domain::profile::{ProcessingMode, ProfileRole};
use crate::domain::vram::{HostSystemStats, InstanceMemoryUsage, VramSnapshot};
use crate::infra::health_probe::InstanceTelemetry;
use crate::infra::port_probe::PortOwnerInfo;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InstanceStatus {
    Stopped,
    Starting,
    Active,
    Restarting,
    Error,
    Stopping,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InstanceState {
    pub profile_id: String,
    pub profile_name: String,
    pub role: ProfileRole,
    pub slug: String,
    pub processing_mode: ProcessingMode,
    pub port: u16,
    pub context_size: u32,
    pub status: InstanceStatus,
    pub activated_at_utc: Option<String>,
    pub activated_at_epoch_ms: Option<u64>,
    pub restart_attempt: u8,
    pub max_restart_attempts: u8,
    pub last_exit_code: Option<i32>,
    pub last_error: Option<String>,
    pub pid: Option<u32>,
    pub model_size_bytes: Option<u64>,
    pub vram_snapshot: Option<VramSnapshot>,
    pub reattached: bool,
    pub auto_restart_paused: bool,
    pub telemetry: Option<InstanceTelemetry>,
    pub memory_warning: Option<String>,
    pub external_port_owner: Option<PortOwnerInfo>,
    pub ram_used_bytes: Option<u64>,
    pub vram_used_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OrphanInstanceInfo {
    pub profile_id: String,
    pub profile_name: String,
    pub pid: u32,
    pub port: u16,
    pub started_at_utc: String,
    pub healthy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VramUpdatedPayload {
    pub vram: Option<VramSnapshot>,
    pub vram_error: Option<String>,
    pub host_stats: HostSystemStats,
    pub instance_memory: Vec<InstanceMemoryUsage>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TelemetryUpdatedPayload {
    pub profile_id: String,
    pub telemetry: InstanceTelemetry,
}

pub trait EventSink: Send + Sync {
    fn emit_instance_state(&self, state: &InstanceState);
    fn emit_shell_line(&self, line: &ShellLine);
    fn emit_alert(&self, alert: &AppAlert);
    fn emit_vram_updated(&self, payload: &VramUpdatedPayload);
    fn emit_telemetry_updated(&self, payload: &TelemetryUpdatedPayload);
    fn emit_orphans_found(&self, orphans: &[OrphanInstanceInfo]);
    fn notify_if_window_hidden(&self, title: &str, body: &str);
    fn refresh_tray(&self) {}
}

pub struct TauriEventSink {
    app: AppHandle,
}

impl TauriEventSink {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl EventSink for TauriEventSink {
    fn emit_instance_state(&self, state: &InstanceState) {
        let _ = self.app.emit("instance:state-changed", state);
    }

    fn emit_shell_line(&self, line: &ShellLine) {
        let _ = self.app.emit("instance:shell-line", line);
    }

    fn emit_alert(&self, alert: &AppAlert) {
        let _ = self.app.emit("alert:triggered", alert);
    }

    fn emit_vram_updated(&self, payload: &VramUpdatedPayload) {
        let _ = self.app.emit("vram:updated", payload);
        let app = self.app.clone();
        let vram = payload.vram.clone();
        let host_stats = payload.host_stats.clone();
        tauri::async_runtime::spawn(async move {
            if let Some(mgr) = app.try_state::<Arc<crate::app::instance_manager::InstanceManager>>()
            {
                let instances = mgr.list_instances().await;
                crate::app::tray::sync_tray_menu_with_stats(
                    &app,
                    &instances,
                    vram.as_ref(),
                    Some(&host_stats),
                );
            }
        });
    }

    fn emit_telemetry_updated(&self, payload: &TelemetryUpdatedPayload) {
        let _ = self.app.emit("telemetry:updated", payload);
    }

    fn emit_orphans_found(&self, orphans: &[OrphanInstanceInfo]) {
        let _ = self.app.emit("recovery:orphans-found", orphans);
    }

    fn notify_if_window_hidden(&self, title: &str, body: &str) {
        let is_visible = self
            .app
            .get_webview_window("main")
            .and_then(|w| w.is_visible().ok())
            .unwrap_or(true);
        if !is_visible {
            let _ = self
                .app
                .notification()
                .builder()
                .title(title)
                .body(body)
                .show();
        }
    }

    fn refresh_tray(&self) {
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            if let Some(mgr) = app.try_state::<Arc<crate::app::instance_manager::InstanceManager>>()
            {
                let instances = mgr.list_instances().await;
                let (vram, host_stats) = mgr.cached_memory_summary().await;
                crate::app::tray::sync_tray_menu_with_stats(
                    &app,
                    &instances,
                    vram.as_ref(),
                    host_stats.as_ref(),
                );
            }
        });
    }
}
