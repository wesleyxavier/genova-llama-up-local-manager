use crate::domain::log_classifier::{AppAlert, ShellLine};
use crate::domain::profile::ProcessingMode;
use crate::domain::vram::{HostSystemStats, VramSnapshot};
use crate::infra::health_probe::InstanceTelemetry;
use serde::{Deserialize, Serialize};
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
    pub processing_mode: ProcessingMode,
    pub port: u16,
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
        let _ = self.app.emit("tray:sync-requested", ());
    }
}
