use crate::app::events::{
    EventSink, InstanceState, InstanceStatus, OrphanInstanceInfo, TelemetryUpdatedPayload,
    VramUpdatedPayload,
};
use crate::domain::config::{ApiError, ApiErrorCode, AppSettings};
use crate::domain::log_classifier::{
    classify_line, AlertKind, AppAlert, ErrorCategory, LogLevel, ShellLine, ShellStream,
};
use crate::domain::profile::{CommandPreview, Profile, ProfileInput, DEFAULT_PROFILE_ID};
use crate::domain::vram::{evaluate_vram_guard, HostSystemStats, VramProvider, VramSnapshot};
use crate::infra::health_probe::{EraseSlotResult, HealthCheckResult, HealthProbe};
use crate::infra::nvml_vram::read_host_system_stats;
use crate::infra::port_probe::PortChecker;
use crate::infra::process_win::{
    is_process_alive_with_creation_time, spawn_llama_process, terminate_pid_force, WinJobHandle,
};
use crate::infra::storage::{
    append_shell_line, clean_old_rotated_logs, clear_instance_logs, export_backup_zip,
    import_backup_zip, load_or_init_config, load_runtime_records, save_config,
    save_runtime_records, CleanLogsResult, PersistedConfig, RuntimeInstanceRecord, StoragePaths,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::{Mutex, Notify, RwLock};
use uuid::Uuid;

pub const MAX_RESTART_ATTEMPTS: u8 = 5;
const IN_MEMORY_SHELL_LIMIT: usize = 2000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VramStatusResponse {
    pub vram: Option<VramSnapshot>,
    pub vram_error: Option<String>,
    pub host_stats: HostSystemStats,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OrphanAction {
    Terminate,
    Reattach,
}

struct RuntimeHandle {
    generation: u64,
    job: Option<Arc<WinJobHandle>>,
    pid: u32,
    creation_time: u64,
    manual_stop: Arc<AtomicBool>,
    skip_backoff: Arc<Notify>,
}

struct ManagerInner {
    paths: StoragePaths,
    settings: AppSettings,
    profiles: Vec<Profile>,
    instances: HashMap<String, InstanceState>,
    runtime_handles: HashMap<String, RuntimeHandle>,
    shell_buffers: HashMap<String, VecDeque<ShellLine>>,
    shell_seq: HashMap<String, u64>,
    alerts: Vec<AppAlert>,
    orphans: Vec<OrphanInstanceInfo>,
    orphan_records: HashMap<String, RuntimeInstanceRecord>,
    generation_counter: u64,
    shutting_down: bool,
    config_warning: Option<String>,
}

pub struct InstanceManager {
    inner: Arc<RwLock<ManagerInner>>,
    vram_provider: Arc<dyn VramProvider>,
    port_checker: Arc<dyn PortChecker>,
    health_probe: Arc<dyn HealthProbe>,
    event_sink: Arc<dyn EventSink>,
    backoff_base_ms: u64,
}

impl InstanceManager {
    pub fn new(
        paths: StoragePaths,
        vram_provider: Arc<dyn VramProvider>,
        port_checker: Arc<dyn PortChecker>,
        health_probe: Arc<dyn HealthProbe>,
        event_sink: Arc<dyn EventSink>,
    ) -> Result<Arc<Self>, ApiError> {
        Self::with_backoff_base_ms(
            paths,
            vram_provider,
            port_checker,
            health_probe,
            event_sink,
            2000,
        )
    }

    pub fn with_backoff_base_ms(
        paths: StoragePaths,
        vram_provider: Arc<dyn VramProvider>,
        port_checker: Arc<dyn PortChecker>,
        health_probe: Arc<dyn HealthProbe>,
        event_sink: Arc<dyn EventSink>,
        backoff_base_ms: u64,
    ) -> Result<Arc<Self>, ApiError> {
        let (cfg, warning) = load_or_init_config(&paths)?;
        if let Some(ref w) = warning {
            tracing::warn!("{w}");
        }

        let mut instances = HashMap::new();
        for p in &cfg.profiles {
            instances.insert(p.id.clone(), stopped_state_for(p));
        }

        let inner = ManagerInner {
            paths,
            settings: cfg.settings,
            profiles: cfg.profiles,
            instances,
            runtime_handles: HashMap::new(),
            shell_buffers: HashMap::new(),
            shell_seq: HashMap::new(),
            alerts: Vec::new(),
            orphans: Vec::new(),
            orphan_records: HashMap::new(),
            generation_counter: 0,
            shutting_down: false,
            config_warning: warning,
        };

        Ok(Arc::new(Self {
            inner: Arc::new(RwLock::new(inner)),
            vram_provider,
            port_checker,
            health_probe,
            event_sink,
            backoff_base_ms,
        }))
    }

    pub async fn take_config_warning(&self) -> Option<String> {
        self.inner.write().await.config_warning.take()
    }

    // -----------------------------------------------------------------------
    // Profiles CRUD
    // -----------------------------------------------------------------------

    pub async fn list_profiles(&self) -> Vec<Profile> {
        self.inner.read().await.profiles.clone()
    }

    pub async fn create_profile(&self, input: ProfileInput) -> Result<Profile, ApiError> {
        let mut guard = self.inner.write().await;
        let now = Utc::now().to_rfc3339();
        let profile = Profile {
            id: Uuid::new_v4().to_string(),
            name: input.name.trim().to_string(),
            is_default: false,
            processing_mode: input.processing_mode,
            executable_path: input.executable_path.trim().to_string(),
            model_path: input.model_path.trim().to_string(),
            context_size: input.context_size,
            threads: input.threads,
            flash_attention: input.flash_attention,
            host: input.host.trim().to_string(),
            allow_network_exposure: input.allow_network_exposure,
            port: input.port,
            extra_args: input.extra_args,
            created_at_utc: now.clone(),
            updated_at_utc: now,
        };
        profile.validate_fields(&guard.profiles)?;

        guard.profiles.push(profile.clone());
        guard
            .instances
            .insert(profile.id.clone(), stopped_state_for(&profile));
        persist_locked(&guard)?;
        Ok(profile)
    }

    pub async fn duplicate_profile(
        &self,
        source_id: &str,
        new_name: String,
        new_port: u16,
    ) -> Result<Profile, ApiError> {
        let mut guard = self.inner.write().await;
        let source = guard
            .profiles
            .iter()
            .find(|p| p.id == source_id)
            .cloned()
            .ok_or_else(|| {
                ApiError::new(
                    ApiErrorCode::ProfileNotFound,
                    "Perfil de origem não encontrado.",
                )
            })?;

        let now = Utc::now().to_rfc3339();
        let copy = Profile {
            id: Uuid::new_v4().to_string(),
            name: new_name.trim().to_string(),
            is_default: false,
            port: new_port,
            created_at_utc: now.clone(),
            updated_at_utc: now,
            ..source
        };
        copy.validate_fields(&guard.profiles)?;

        guard.profiles.push(copy.clone());
        guard
            .instances
            .insert(copy.id.clone(), stopped_state_for(&copy));
        persist_locked(&guard)?;
        Ok(copy)
    }

    pub async fn update_profile(&self, id: &str, input: ProfileInput) -> Result<Profile, ApiError> {
        let mut guard = self.inner.write().await;
        if let Some(inst) = guard.instances.get(id) {
            if is_busy_status(inst.status) {
                return Err(ApiError::new(
                    ApiErrorCode::InstanceAlreadyActive,
                    "Pare a instância antes de editar este perfil.",
                ));
            }
        }

        let existing_idx = guard
            .profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| {
                ApiError::new(ApiErrorCode::ProfileNotFound, "Perfil não encontrado.")
            })?;

        let current = &guard.profiles[existing_idx];
        let updated = Profile {
            id: current.id.clone(),
            name: if current.is_default && input.name.trim().is_empty() {
                current.name.clone()
            } else {
                input.name.trim().to_string()
            },
            is_default: current.is_default,
            processing_mode: input.processing_mode,
            executable_path: input.executable_path.trim().to_string(),
            model_path: input.model_path.trim().to_string(),
            context_size: input.context_size,
            threads: input.threads,
            flash_attention: input.flash_attention,
            host: input.host.trim().to_string(),
            allow_network_exposure: input.allow_network_exposure,
            port: input.port,
            extra_args: input.extra_args,
            created_at_utc: current.created_at_utc.clone(),
            updated_at_utc: Utc::now().to_rfc3339(),
        };

        updated.validate_fields(&guard.profiles)?;
        guard.profiles[existing_idx] = updated.clone();
        if let Some(inst) = guard.instances.get_mut(id) {
            inst.profile_name = updated.name.clone();
            inst.processing_mode = updated.processing_mode;
            inst.port = updated.port;
        }
        persist_locked(&guard)?;
        if let Some(inst) = guard.instances.get(id) {
            self.event_sink.emit_instance_state(inst);
        }
        Ok(updated)
    }

    pub async fn delete_profile(&self, id: &str) -> Result<(), ApiError> {
        let mut guard = self.inner.write().await;
        let idx = guard
            .profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| {
                ApiError::new(ApiErrorCode::ProfileNotFound, "Perfil não encontrado.")
            })?;

        if guard.profiles[idx].is_default || id == DEFAULT_PROFILE_ID {
            return Err(ApiError::new(
                ApiErrorCode::DefaultProfileProtected,
                "O perfil padrão não pode ser excluído; utilize 'Restaurar padrão'.",
            ));
        }
        if let Some(inst) = guard.instances.get(id) {
            if is_busy_status(inst.status) {
                return Err(ApiError::new(
                    ApiErrorCode::InstanceAlreadyActive,
                    "Pare a instância antes de excluir este perfil.",
                ));
            }
        }

        guard.profiles.remove(idx);
        guard.instances.remove(id);
        guard.shell_buffers.remove(id);
        persist_locked(&guard)?;
        Ok(())
    }

    pub async fn restore_default_profile(&self) -> Result<Profile, ApiError> {
        let mut guard = self.inner.write().await;
        let idx = guard
            .profiles
            .iter()
            .position(|p| p.is_default || p.id == DEFAULT_PROFILE_ID)
            .ok_or_else(|| {
                ApiError::new(
                    ApiErrorCode::ProfileNotFound,
                    "Perfil padrão não encontrado.",
                )
            })?;

        if let Some(inst) = guard.instances.get(&guard.profiles[idx].id) {
            if is_busy_status(inst.status) {
                return Err(ApiError::new(
                    ApiErrorCode::InstanceAlreadyActive,
                    "Pare a instância do perfil padrão antes de restaurar os padrões de fábrica.",
                ));
            }
        }

        guard.profiles[idx].restore_factory_defaults();
        let restored = guard.profiles[idx].clone();
        if let Some(inst) = guard.instances.get_mut(&restored.id) {
            *inst = stopped_state_for(&restored);
        }
        persist_locked(&guard)?;
        Ok(restored)
    }

    pub fn preview_profile_command(&self, input: ProfileInput) -> CommandPreview {
        let temp = Profile {
            id: "preview".into(),
            name: input.name,
            is_default: false,
            processing_mode: input.processing_mode,
            executable_path: input.executable_path,
            model_path: input.model_path,
            context_size: input.context_size,
            threads: input.threads,
            flash_attention: input.flash_attention,
            host: input.host,
            allow_network_exposure: input.allow_network_exposure,
            port: input.port,
            extra_args: input.extra_args,
            created_at_utc: String::new(),
            updated_at_utc: String::new(),
        };
        temp.build_command_preview()
    }

    // -----------------------------------------------------------------------
    // Instances & Telemetry
    // -----------------------------------------------------------------------

    pub async fn list_instances(&self) -> Vec<InstanceState> {
        let guard = self.inner.read().await;
        guard
            .profiles
            .iter()
            .filter_map(|p| guard.instances.get(&p.id).cloned())
            .collect()
    }

    pub async fn get_vram_status(&self) -> VramStatusResponse {
        let host_stats = read_host_system_stats();
        match self.vram_provider.read_vram() {
            Ok(vram) => VramStatusResponse {
                vram: Some(vram),
                vram_error: None,
                host_stats,
            },
            Err(e) => VramStatusResponse {
                vram: None,
                vram_error: Some(e.message),
                host_stats,
            },
        }
    }

    pub async fn start_instance(
        self: &Arc<Self>,
        profile_id: &str,
    ) -> Result<InstanceState, ApiError> {
        let (
            profile,
            model_size_bytes,
            vram_snapshot,
            generation,
            cmd_preview,
            startup_timeout_secs,
            manual_stop,
            skip_backoff,
        ) = {
            let mut guard = self.inner.write().await;
            let profile = guard
                .profiles
                .iter()
                .find(|p| p.id == profile_id)
                .cloned()
                .ok_or_else(|| {
                    ApiError::new(ApiErrorCode::ProfileNotFound, "Perfil não encontrado.")
                })?;

            if let Some(inst) = guard.instances.get(profile_id) {
                if is_busy_status(inst.status) {
                    return Err(ApiError::new(
                        ApiErrorCode::InstanceAlreadyActive,
                        format!(
                            "O perfil '{}' já possui uma instância em execução.",
                            profile.name
                        ),
                    ));
                }
            }

            let model_size_bytes = profile.validate_for_activation(&guard.profiles)?;
            let vram_guard =
                self.validate_runtime_guards_locked(&guard, &profile, model_size_bytes)?;

            guard.generation_counter += 1;
            let generation = guard.generation_counter;
            let cmd_preview = profile.build_command_preview();
            let startup_timeout_secs = guard.settings.startup_timeout_secs;
            let manual_stop = Arc::new(AtomicBool::new(false));
            let skip_backoff = Arc::new(Notify::new());
            let vram_snapshot = vram_guard.map(|g| VramSnapshot {
                gpu_name: g.gpu_name,
                total_bytes: g.total_bytes,
                used_bytes: g.used_bytes,
                free_bytes: g.free_bytes,
                gpu_temperature_c: None,
                driver_version: None,
            });

            let state = InstanceState {
                profile_id: profile.id.clone(),
                profile_name: profile.name.clone(),
                processing_mode: profile.processing_mode,
                port: profile.port,
                status: InstanceStatus::Starting,
                activated_at_utc: None,
                activated_at_epoch_ms: None,
                restart_attempt: 0,
                max_restart_attempts: MAX_RESTART_ATTEMPTS,
                last_exit_code: None,
                last_error: None,
                pid: None,
                model_size_bytes: Some(model_size_bytes),
                vram_snapshot: vram_snapshot.clone(),
                reattached: false,
                auto_restart_paused: false,
                telemetry: None,
            };
            guard.instances.insert(profile.id.clone(), state.clone());
            self.event_sink.emit_instance_state(&state);
            self.event_sink.refresh_tray();

            (
                profile,
                model_size_bytes,
                vram_snapshot,
                generation,
                cmd_preview,
                startup_timeout_secs,
                manual_stop,
                skip_backoff,
            )
        };

        self.record_system_line(
            &profile,
            LogLevel::Info,
            format!("Iniciando instância: {}", cmd_preview.display_line),
            None,
        )
        .await;

        let spawned = match spawn_llama_process(&cmd_preview.executable, &cmd_preview.args) {
            Ok(s) => s,
            Err(err) => {
                let mut guard = self.inner.write().await;
                if let Some(inst) = guard.instances.get_mut(profile_id) {
                    inst.status = InstanceStatus::Error;
                    inst.last_error = Some(err.message.clone());
                    self.event_sink.emit_instance_state(inst);
                }
                self.event_sink.refresh_tray();
                return Err(err);
            }
        };

        let pid = spawned.pid;
        let creation_time = spawned.creation_time;
        let job = Arc::new(spawned.job);
        let mut child = spawned.child;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        {
            let mut guard = self.inner.write().await;
            guard.runtime_handles.insert(
                profile.id.clone(),
                RuntimeHandle {
                    generation,
                    job: Some(Arc::clone(&job)),
                    pid,
                    creation_time,
                    manual_stop: Arc::clone(&manual_stop),
                    skip_backoff: Arc::clone(&skip_backoff),
                },
            );
            if let Some(inst) = guard.instances.get_mut(&profile.id) {
                inst.pid = Some(pid);
                inst.model_size_bytes = Some(model_size_bytes);
                inst.vram_snapshot = vram_snapshot;
                self.event_sink.emit_instance_state(inst);
            }
            let _ = sync_runtime_file_locked(&guard);
        }

        let current_state = self
            .inner
            .read()
            .await
            .instances
            .get(&profile.id)
            .cloned()
            .unwrap();

        self.spawn_io_readers(&profile, stdout, stderr);
        self.spawn_lifecycle_supervisor(
            profile,
            generation,
            child,
            job,
            manual_stop,
            skip_backoff,
            startup_timeout_secs,
            0,
        );

        Ok(current_state)
    }

    pub async fn stop_instance(
        self: &Arc<Self>,
        profile_id: &str,
    ) -> Result<InstanceState, ApiError> {
        let (job_opt, pid_opt) = {
            let mut guard = self.inner.write().await;
            let inst_pid = {
                let inst = guard.instances.get_mut(profile_id).ok_or_else(|| {
                    ApiError::new(ApiErrorCode::ProfileNotFound, "Instância não encontrada.")
                })?;

                if inst.status == InstanceStatus::Stopped {
                    return Ok(inst.clone());
                }

                inst.status = InstanceStatus::Stopping;
                inst.auto_restart_paused = false;
                self.event_sink.emit_instance_state(inst);
                inst.pid
            };

            if let Some(handle) = guard.runtime_handles.get(profile_id) {
                handle.manual_stop.store(true, Ordering::SeqCst);
                handle.skip_backoff.notify_waiters();
                (handle.job.clone(), Some(handle.pid))
            } else {
                (None, inst_pid)
            }
        };

        if let Some(job) = job_opt {
            let _ = job.terminate_tree();
        } else if let Some(pid) = pid_opt {
            let _ = terminate_pid_force(pid);
        }

        let state = {
            let mut guard = self.inner.write().await;
            guard.runtime_handles.remove(profile_id);
            let _ = sync_runtime_file_locked(&guard);

            let profile_opt = guard.profiles.iter().find(|p| p.id == profile_id).cloned();
            let inst = guard.instances.get_mut(profile_id).unwrap();
            inst.status = InstanceStatus::Stopped;
            inst.pid = None;
            inst.activated_at_utc = None;
            inst.activated_at_epoch_ms = None;
            inst.restart_attempt = 0;
            inst.telemetry = None;
            inst.reattached = false;
            let cloned = inst.clone();
            self.event_sink.emit_instance_state(&cloned);
            self.event_sink.refresh_tray();
            if let Some(p) = profile_opt {
                drop(guard);
                self.record_system_line(
                    &p,
                    LogLevel::Info,
                    "Instância encerrada pelo usuário.".to_string(),
                    None,
                )
                .await;
            }
            cloned
        };

        self.emit_current_vram().await;
        Ok(state)
    }

    pub async fn restart_instance(
        self: &Arc<Self>,
        profile_id: &str,
    ) -> Result<InstanceState, ApiError> {
        let _ = self.stop_instance(profile_id).await?;
        tokio::time::sleep(Duration::from_millis(120)).await;
        self.start_instance(profile_id).await
    }

    pub async fn shutdown_all(self: &Arc<Self>) {
        let handles: Vec<(String, Option<Arc<WinJobHandle>>, Option<u32>)> = {
            let mut guard = self.inner.write().await;
            guard.shutting_down = true;
            guard
                .instances
                .iter()
                .filter(|(_, inst)| is_busy_status(inst.status) || inst.pid.is_some())
                .map(|(id, inst)| {
                    let h = guard.runtime_handles.get(id);
                    if let Some(handle) = h {
                        handle.manual_stop.store(true, Ordering::SeqCst);
                        handle.skip_backoff.notify_waiters();
                    }
                    (
                        id.clone(),
                        h.and_then(|x| x.job.clone()),
                        h.map(|x| x.pid).or(inst.pid),
                    )
                })
                .collect()
        };

        for (_, job_opt, pid_opt) in handles {
            if let Some(job) = job_opt {
                let _ = job.terminate_tree();
            } else if let Some(pid) = pid_opt {
                let _ = terminate_pid_force(pid);
            }
        }

        let mut guard = self.inner.write().await;
        guard.runtime_handles.clear();
        for inst in guard.instances.values_mut() {
            inst.status = InstanceStatus::Stopped;
            inst.pid = None;
            inst.telemetry = None;
        }
        let _ = save_runtime_records(&guard.paths, &[]);
    }

    pub async fn test_instance_health(
        &self,
        profile_id: &str,
    ) -> Result<HealthCheckResult, ApiError> {
        let port = {
            let guard = self.inner.read().await;
            guard
                .instances
                .get(profile_id)
                .map(|i| i.port)
                .ok_or_else(|| {
                    ApiError::new(ApiErrorCode::ProfileNotFound, "Instância não encontrada.")
                })?
        };
        Ok(self.health_probe.check_health(port).await)
    }

    pub async fn erase_slot_kv_cache(
        &self,
        profile_id: &str,
        slot_id: Option<u16>,
    ) -> Result<EraseSlotResult, ApiError> {
        let port = {
            let guard = self.inner.read().await;
            let inst = guard.instances.get(profile_id).ok_or_else(|| {
                ApiError::new(ApiErrorCode::ProfileNotFound, "Instância não encontrada.")
            })?;
            if inst.status != InstanceStatus::Active {
                return Err(ApiError::new(
                    ApiErrorCode::ValidationError,
                    "A instância precisa estar ativa para limpar o KV cache.",
                ));
            }
            inst.port
        };
        self.health_probe
            .erase_slot(port, slot_id.unwrap_or(0))
            .await
    }

    pub async fn skip_restart_backoff(&self, profile_id: &str) -> Result<InstanceState, ApiError> {
        let guard = self.inner.read().await;
        let inst = guard.instances.get(profile_id).cloned().ok_or_else(|| {
            ApiError::new(ApiErrorCode::ProfileNotFound, "Instância não encontrada.")
        })?;
        if let Some(handle) = guard.runtime_handles.get(profile_id) {
            handle.skip_backoff.notify_waiters();
        }
        Ok(inst)
    }

    pub async fn toggle_auto_restart_pause(
        &self,
        profile_id: &str,
        paused: bool,
    ) -> Result<InstanceState, ApiError> {
        let mut guard = self.inner.write().await;
        let inst = guard.instances.get_mut(profile_id).ok_or_else(|| {
            ApiError::new(ApiErrorCode::ProfileNotFound, "Instância não encontrada.")
        })?;
        inst.auto_restart_paused = paused;
        let cloned = inst.clone();
        self.event_sink.emit_instance_state(&cloned);
        if !paused {
            if let Some(handle) = guard.runtime_handles.get(profile_id) {
                handle.skip_backoff.notify_waiters();
            }
        }
        Ok(cloned)
    }

    pub async fn clear_instance_error(
        self: &Arc<Self>,
        profile_id: &str,
        retry_now: bool,
    ) -> Result<InstanceState, ApiError> {
        {
            let mut guard = self.inner.write().await;
            let inst = guard.instances.get_mut(profile_id).ok_or_else(|| {
                ApiError::new(ApiErrorCode::ProfileNotFound, "Instância não encontrada.")
            })?;
            if inst.status != InstanceStatus::Error {
                return Ok(inst.clone());
            }
            inst.status = InstanceStatus::Stopped;
            inst.restart_attempt = 0;
            inst.last_error = None;
            inst.last_exit_code = None;
            self.event_sink.emit_instance_state(inst);
        }

        if retry_now {
            return self.start_instance(profile_id).await;
        }

        Ok(self
            .inner
            .read()
            .await
            .instances
            .get(profile_id)
            .unwrap()
            .clone())
    }

    pub async fn increase_context_and_restart(
        self: &Arc<Self>,
        profile_id: &str,
        new_context_size: u32,
    ) -> Result<InstanceState, ApiError> {
        let _ = self.stop_instance(profile_id).await?;
        {
            let mut guard = self.inner.write().await;
            let idx = guard
                .profiles
                .iter()
                .position(|p| p.id == profile_id)
                .ok_or_else(|| {
                    ApiError::new(ApiErrorCode::ProfileNotFound, "Perfil não encontrado.")
                })?;
            let mut updated = guard.profiles[idx].clone();
            updated.context_size = new_context_size;
            updated.updated_at_utc = Utc::now().to_rfc3339();
            updated.validate_fields(&guard.profiles)?;
            guard.profiles[idx] = updated;
            persist_locked(&guard)?;
        }
        self.start_instance(profile_id).await
    }

    // -----------------------------------------------------------------------
    // Shell Logs, Alerts & Settings
    // -----------------------------------------------------------------------

    pub async fn get_shell_history(
        &self,
        profile_id: &str,
        limit: Option<usize>,
    ) -> Vec<ShellLine> {
        let guard = self.inner.read().await;
        let Some(buf) = guard.shell_buffers.get(profile_id) else {
            return Vec::new();
        };
        let lim = limit.unwrap_or(IN_MEMORY_SHELL_LIMIT);
        let skip = buf.len().saturating_sub(lim);
        buf.iter().skip(skip).cloned().collect()
    }

    pub async fn clear_shell_history(&self, profile_id: &str) -> Result<(), ApiError> {
        let paths = {
            let mut guard = self.inner.write().await;
            guard.shell_buffers.remove(profile_id);
            guard.paths.clone()
        };
        clear_instance_logs(&paths, profile_id)
    }

    pub async fn export_shell_logs(
        &self,
        profile_id: &str,
        target_path: &Path,
    ) -> Result<(), ApiError> {
        let lines = self.get_shell_history(profile_id, None).await;
        let content = lines
            .into_iter()
            .map(|l| {
                format!(
                    "[{}] [{:?}] [{:?}] {}",
                    l.timestamp_utc, l.stream, l.level, l.text
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(target_path, content).map_err(|e| {
            ApiError::new(
                ApiErrorCode::StorageError,
                format!("Falha ao exportar logs: {e}"),
            )
        })
    }

    pub async fn list_alerts(&self) -> Vec<AppAlert> {
        self.inner.read().await.alerts.clone()
    }

    pub async fn acknowledge_alert(&self, alert_id: &str) {
        let mut guard = self.inner.write().await;
        if let Some(a) = guard.alerts.iter_mut().find(|a| a.id == alert_id) {
            a.acknowledged = true;
        }
    }

    pub async fn get_settings(&self) -> AppSettings {
        self.inner.read().await.settings.clone()
    }

    pub async fn update_settings(
        &self,
        mut settings: AppSettings,
    ) -> Result<AppSettings, ApiError> {
        let mut guard = self.inner.write().await;
        settings.schema_version = guard.settings.schema_version;
        settings.validate()?;
        guard.settings = settings.clone();
        persist_locked(&guard)?;
        Ok(settings)
    }

    pub async fn data_dir_path(&self) -> std::path::PathBuf {
        self.inner.read().await.paths.base_dir.clone()
    }

    pub async fn clean_old_logs(&self) -> Result<CleanLogsResult, ApiError> {
        let paths = self.inner.read().await.paths.clone();
        clean_old_rotated_logs(&paths)
    }

    pub async fn export_backup_zip(&self, target_path: &Path) -> Result<(), ApiError> {
        let paths = self.inner.read().await.paths.clone();
        export_backup_zip(&paths, target_path)
    }

    pub async fn import_backup_zip(&self, source_path: &Path) -> Result<usize, ApiError> {
        let mut guard = self.inner.write().await;
        if guard.instances.values().any(|i| is_busy_status(i.status)) {
            return Err(ApiError::new(
                ApiErrorCode::InstanceAlreadyActive,
                "Pare todas as instâncias ativas antes de restaurar um backup.",
            ));
        }
        let restored = import_backup_zip(&guard.paths, source_path)?;
        let count = restored.profiles.len();
        guard.settings = restored.settings;
        guard.profiles = restored.profiles;
        guard.instances.clear();
        let rebuilt: Vec<(String, InstanceState)> = guard
            .profiles
            .iter()
            .map(|p| (p.id.clone(), stopped_state_for(p)))
            .collect();
        for (id, st) in rebuilt {
            guard.instances.insert(id, st);
        }
        Ok(count)
    }

    // -----------------------------------------------------------------------
    // Crash Recovery (FR-031)
    // -----------------------------------------------------------------------

    pub async fn scan_orphans_on_startup(&self) -> Vec<OrphanInstanceInfo> {
        let (records, paths) = {
            let guard = self.inner.read().await;
            (load_runtime_records(&guard.paths), guard.paths.clone())
        };

        let mut alive = Vec::new();
        let mut alive_records = HashMap::new();

        for rec in records {
            if is_process_alive_with_creation_time(rec.pid, rec.process_creation_time) {
                let hc = self.health_probe.check_health(rec.port).await;
                alive.push(OrphanInstanceInfo {
                    profile_id: rec.profile_id.clone(),
                    profile_name: rec.profile_name.clone(),
                    pid: rec.pid,
                    port: rec.port,
                    started_at_utc: rec.started_at_utc.clone(),
                    healthy: hc.healthy,
                });
                alive_records.insert(rec.profile_id.clone(), rec);
            }
        }

        if alive.is_empty() {
            let _ = save_runtime_records(&paths, &[]);
        } else {
            let mut guard = self.inner.write().await;
            guard.orphans = alive.clone();
            guard.orphan_records = alive_records;
            self.event_sink.emit_orphans_found(&alive);
        }

        alive
    }

    pub async fn get_orphan_instances(&self) -> Vec<OrphanInstanceInfo> {
        self.inner.read().await.orphans.clone()
    }

    pub async fn resolve_orphan_instance(
        self: &Arc<Self>,
        profile_id: &str,
        action: OrphanAction,
    ) -> Result<InstanceState, ApiError> {
        let rec = {
            let mut guard = self.inner.write().await;
            guard.orphans.retain(|o| o.profile_id != profile_id);
            guard.orphan_records.remove(profile_id).ok_or_else(|| {
                ApiError::new(
                    ApiErrorCode::ProfileNotFound,
                    "Instância remanescente não encontrada.",
                )
            })?
        };

        match action {
            OrphanAction::Terminate => {
                let _ = terminate_pid_force(rec.pid);
                let guard = self.inner.read().await;
                let state =
                    guard
                        .instances
                        .get(profile_id)
                        .cloned()
                        .unwrap_or_else(|| InstanceState {
                            profile_id: rec.profile_id.clone(),
                            profile_name: rec.profile_name.clone(),
                            processing_mode: crate::domain::profile::ProcessingMode::Gpu,
                            port: rec.port,
                            status: InstanceStatus::Stopped,
                            activated_at_utc: None,
                            activated_at_epoch_ms: None,
                            restart_attempt: 0,
                            max_restart_attempts: MAX_RESTART_ATTEMPTS,
                            last_exit_code: None,
                            last_error: None,
                            pid: None,
                            model_size_bytes: None,
                            vram_snapshot: None,
                            reattached: false,
                            auto_restart_paused: false,
                            telemetry: None,
                        });
                let _ = sync_runtime_file_locked(&guard);
                self.event_sink.emit_instance_state(&state);
                Ok(state)
            }
            OrphanAction::Reattach => {
                let epoch_ms = DateTime::parse_from_rfc3339(&rec.started_at_utc)
                    .map(|dt| u64::try_from(dt.timestamp_millis()).unwrap_or(0))
                    .ok();
                let mut guard = self.inner.write().await;
                guard.generation_counter += 1;
                let generation = guard.generation_counter;
                let manual_stop = Arc::new(AtomicBool::new(false));
                let skip_backoff = Arc::new(Notify::new());

                guard.runtime_handles.insert(
                    profile_id.to_string(),
                    RuntimeHandle {
                        generation,
                        job: None,
                        pid: rec.pid,
                        creation_time: rec.process_creation_time,
                        manual_stop: Arc::clone(&manual_stop),
                        skip_backoff,
                    },
                );

                let state = {
                    let entry = guard
                        .instances
                        .entry(profile_id.to_string())
                        .or_insert_with(|| InstanceState {
                            profile_id: rec.profile_id.clone(),
                            profile_name: rec.profile_name.clone(),
                            processing_mode: crate::domain::profile::ProcessingMode::Gpu,
                            port: rec.port,
                            status: InstanceStatus::Active,
                            activated_at_utc: None,
                            activated_at_epoch_ms: None,
                            restart_attempt: 0,
                            max_restart_attempts: MAX_RESTART_ATTEMPTS,
                            last_exit_code: None,
                            last_error: None,
                            pid: None,
                            model_size_bytes: None,
                            vram_snapshot: None,
                            reattached: true,
                            auto_restart_paused: false,
                            telemetry: None,
                        });
                    entry.status = InstanceStatus::Active;
                    entry.pid = Some(rec.pid);
                    entry.port = rec.port;
                    entry.activated_at_utc = Some(rec.started_at_utc.clone());
                    entry.activated_at_epoch_ms = epoch_ms;
                    entry.reattached = true;
                    entry.clone()
                };

                let _ = sync_runtime_file_locked(&guard);
                self.event_sink.emit_instance_state(&state);
                self.event_sink.refresh_tray();

                let mgr = Arc::clone(self);
                let pid = rec.pid;
                let creation_time = rec.process_creation_time;
                let port = rec.port;
                let pid_profile_id = rec.profile_id;
                tokio::spawn(async move {
                    loop {
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        if manual_stop.load(Ordering::SeqCst) {
                            break;
                        }
                        if !is_process_alive_with_creation_time(pid, creation_time) {
                            let mut g = mgr.inner.write().await;
                            let is_current = g
                                .runtime_handles
                                .get(&pid_profile_id)
                                .map(|h| h.generation == generation)
                                .unwrap_or(false);
                            if !is_current {
                                break;
                            }
                            g.runtime_handles.remove(&pid_profile_id);
                            if let Some(inst) = g.instances.get_mut(&pid_profile_id) {
                                inst.status = InstanceStatus::Error;
                                inst.pid = None;
                                inst.last_error = Some("Instância reassumida encerrou.".into());
                                mgr.event_sink.emit_instance_state(inst);
                            }
                            let _ = sync_runtime_file_locked(&g);
                            break;
                        }
                        if let Some(telemetry) = mgr.health_probe.fetch_telemetry(port).await {
                            let mut g = mgr.inner.write().await;
                            if let Some(inst) = g.instances.get_mut(&pid_profile_id) {
                                inst.telemetry = Some(telemetry.clone());
                            }
                            mgr.event_sink
                                .emit_telemetry_updated(&TelemetryUpdatedPayload {
                                    profile_id: pid_profile_id.clone(),
                                    telemetry,
                                });
                        }
                    }
                });

                Ok(state)
            }
        }
    }

    // -----------------------------------------------------------------------
    // Internal Helpers & Supervisors
    // -----------------------------------------------------------------------

    fn validate_runtime_guards_locked(
        &self,
        guard: &ManagerInner,
        profile: &Profile,
        model_size_bytes: u64,
    ) -> Result<Option<crate::domain::vram::VramGuardResult>, ApiError> {
        // 1. Canonical config uniqueness (FR-010)
        let target_key = profile.canonical_config_key();
        for (other_id, inst) in &guard.instances {
            if other_id != &profile.id && is_busy_status(inst.status) {
                if let Some(other_prof) = guard.profiles.iter().find(|p| p.id == *other_id) {
                    if other_prof.canonical_config_key() == target_key {
                        return Err(ApiError::new(
                            ApiErrorCode::DuplicateActiveConfig,
                            format!(
                                "Já existe uma instância ativa ('{}', porta {}) com exatamente a mesma configuração.",
                                other_prof.name, other_prof.port
                            ),
                        ));
                    }
                }
            }
        }

        // 2. Port exclusivity across managed instances + OS sockets (FR-011)
        for (other_id, inst) in &guard.instances {
            if other_id != &profile.id && is_busy_status(inst.status) && inst.port == profile.port {
                return Err(ApiError {
                    code: ApiErrorCode::PortInUse,
                    field: Some("port".into()),
                    message: format!(
                        "A porta {} já está alocada pela instância '{}'.",
                        profile.port, inst.profile_name
                    ),
                    details: None,
                });
            }
        }
        self.port_checker
            .ensure_port_free(&profile.host, profile.port)?;

        // 3. VRAM guard (FR-012 / FR-012a)
        let active_gpu_names: Vec<String> = guard
            .instances
            .values()
            .filter(|i| {
                i.profile_id != profile.id
                    && is_busy_status(i.status)
                    && i.processing_mode == crate::domain::profile::ProcessingMode::Gpu
            })
            .map(|i| format!("{} (porta {})", i.profile_name, i.port))
            .collect();

        evaluate_vram_guard(
            profile.processing_mode,
            model_size_bytes,
            guard.settings.vram_context_reserve_bytes,
            &*self.vram_provider,
            &active_gpu_names,
        )
    }

    fn spawn_io_readers(
        self: &Arc<Self>,
        profile: &Profile,
        stdout: Option<tokio::process::ChildStdout>,
        stderr: Option<tokio::process::ChildStderr>,
    ) {
        if let Some(out) = stdout {
            let mgr = Arc::clone(self);
            let prof = profile.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(out).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    mgr.handle_process_line(&prof, ShellStream::Stdout, line)
                        .await;
                }
            });
        }

        if let Some(err) = stderr {
            let mgr = Arc::clone(self);
            let prof = profile.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(err).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    mgr.handle_process_line(&prof, ShellStream::Stderr, line)
                        .await;
                }
            });
        }
    }

    async fn handle_process_line(&self, profile: &Profile, stream: ShellStream, text: String) {
        let (line, alert_opt, paths, max_bytes, max_rotated) = {
            let mut guard = self.inner.write().await;
            let seq = guard
                .shell_seq
                .entry(profile.id.clone())
                .and_modify(|s| *s += 1)
                .or_insert(1);
            let seq_val = *seq;

            let (line, alert_opt) = classify_line(
                &profile.id,
                &profile.name,
                profile.port,
                profile.context_size,
                stream,
                text,
                seq_val,
            );

            let buf = guard
                .shell_buffers
                .entry(profile.id.clone())
                .or_insert_with(VecDeque::new);
            if buf.len() >= IN_MEMORY_SHELL_LIMIT {
                buf.pop_front();
            }
            buf.push_back(line.clone());

            if let Some(ref alert) = alert_opt {
                guard.alerts.insert(0, alert.clone());
                if guard.alerts.len() > 100 {
                    guard.alerts.truncate(100);
                }
            }

            (
                line,
                alert_opt,
                guard.paths.clone(),
                guard.settings.max_shell_log_bytes,
                guard.settings.max_rotated_files,
            )
        };

        let _ = append_shell_line(&paths, &profile.id, &line, max_bytes, max_rotated);
        self.event_sink.emit_shell_line(&line);
        if let Some(alert) = alert_opt {
            self.event_sink.emit_alert(&alert);
            if alert.kind == AlertKind::ContextLimitExceeded {
                self.event_sink
                    .notify_if_window_hidden(&alert.title, &alert.message);
            }
        }
    }

    async fn record_system_line(
        &self,
        profile: &Profile,
        level: LogLevel,
        text: String,
        error_category: Option<ErrorCategory>,
    ) {
        let (line, paths, max_bytes, max_rotated) = {
            let mut guard = self.inner.write().await;
            let seq = guard
                .shell_seq
                .entry(profile.id.clone())
                .and_modify(|s| *s += 1)
                .or_insert(1);
            let line = ShellLine {
                seq: *seq,
                profile_id: profile.id.clone(),
                timestamp_utc: Utc::now().to_rfc3339(),
                stream: ShellStream::System,
                level,
                text,
                error_category,
            };
            let buf = guard
                .shell_buffers
                .entry(profile.id.clone())
                .or_insert_with(VecDeque::new);
            if buf.len() >= IN_MEMORY_SHELL_LIMIT {
                buf.pop_front();
            }
            buf.push_back(line.clone());
            (
                line,
                guard.paths.clone(),
                guard.settings.max_shell_log_bytes,
                guard.settings.max_rotated_files,
            )
        };
        let _ = append_shell_line(&paths, &profile.id, &line, max_bytes, max_rotated);
        self.event_sink.emit_shell_line(&line);
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_lifecycle_supervisor(
        self: &Arc<Self>,
        profile: Profile,
        mut generation: u64,
        child: tokio::process::Child,
        mut job: Arc<WinJobHandle>,
        mut manual_stop: Arc<AtomicBool>,
        mut skip_backoff: Arc<Notify>,
        startup_timeout_secs: u32,
        mut attempt: u8,
    ) {
        let mgr = Arc::clone(self);
        tokio::spawn(async move {
            let active_child = Arc::new(Mutex::new(Some(child)));
            let _ = generation;

            loop {
                let Some(mut running_child) = active_child.lock().await.take() else {
                    break;
                };

                // Phase A: Wait for /health 200 OK or early exit or startup timeout
                let deadline = tokio::time::sleep(Duration::from_secs(startup_timeout_secs as u64));
                tokio::pin!(deadline);

                enum StartupOutcome {
                    Healthy(Box<tokio::process::Child>),
                    Exited(Option<i32>),
                    Timeout,
                }

                let outcome = loop {
                    tokio::select! {
                        status = running_child.wait() => {
                            let code = status.ok().and_then(|s| s.code());
                            break StartupOutcome::Exited(code);
                        }
                        _ = &mut deadline => {
                            break StartupOutcome::Timeout;
                        }
                        _ = tokio::time::sleep(Duration::from_millis(100)) => {
                            let hc = mgr.health_probe.check_health(profile.port).await;
                            if hc.healthy {
                                break StartupOutcome::Healthy(Box::new(running_child));
                            }
                        }
                    }
                };

                let mut crash_reason: Option<(Option<i32>, String)> = None;

                match outcome {
                    StartupOutcome::Healthy(mut healthy_child) => {
                        attempt = 0;
                        let now = Utc::now();
                        let epoch_ms = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map(|d| u64::try_from(d.as_millis()).unwrap_or(0))
                            .unwrap_or(0);
                        {
                            let mut guard = mgr.inner.write().await;
                            if manual_stop.load(Ordering::SeqCst) || guard.shutting_down {
                                break;
                            }
                            if let Some(inst) = guard.instances.get_mut(&profile.id) {
                                inst.status = InstanceStatus::Active;
                                inst.activated_at_utc = Some(now.to_rfc3339());
                                inst.activated_at_epoch_ms = Some(epoch_ms);
                                inst.restart_attempt = 0;
                                inst.last_error = None;
                                mgr.event_sink.emit_instance_state(inst);
                            }
                            let _ = sync_runtime_file_locked(&guard);
                        }
                        mgr.event_sink.refresh_tray();
                        mgr.emit_current_vram().await;
                        mgr.record_system_line(
                            &profile,
                            LogLevel::Info,
                            format!(
                                "Servidor saudável em http://{}:{} (/health 200 OK).",
                                profile.host, profile.port
                            ),
                            None,
                        )
                        .await;

                        // Phase B: Active monitor & local telemetry loop
                        loop {
                            tokio::select! {
                                status = healthy_child.wait() => {
                                    let code = status.ok().and_then(|s| s.code());
                                    if !manual_stop.load(Ordering::SeqCst) {
                                        crash_reason = Some((
                                            code,
                                            format!(
                                                "Instância '{}' encerrou inesperadamente (código de saída: {}).",
                                                profile.name,
                                                code.map(|c| c.to_string()).unwrap_or_else(|| "desconhecido".into())
                                            ),
                                        ));
                                    }
                                    break;
                                }
                                _ = tokio::time::sleep(Duration::from_secs(2)) => {
                                    if manual_stop.load(Ordering::SeqCst) {
                                        break;
                                    }
                                    if let Some(telemetry) = mgr.health_probe.fetch_telemetry(profile.port).await {
                                        let mut guard = mgr.inner.write().await;
                                        if let Some(inst) = guard.instances.get_mut(&profile.id) {
                                            inst.telemetry = Some(telemetry.clone());
                                        }
                                        mgr.event_sink.emit_telemetry_updated(&TelemetryUpdatedPayload {
                                            profile_id: profile.id.clone(),
                                            telemetry,
                                        });
                                    }
                                }
                            }
                        }
                    }
                    StartupOutcome::Exited(code) => {
                        if !manual_stop.load(Ordering::SeqCst) {
                            crash_reason = Some((
                                code,
                                format!(
                                    "Processo encerrou durante a inicialização (código de saída: {}).",
                                    code.map(|c| c.to_string()).unwrap_or_else(|| "desconhecido".into())
                                ),
                            ));
                        }
                    }
                    StartupOutcome::Timeout => {
                        let _ = job.terminate_tree();
                        if !manual_stop.load(Ordering::SeqCst) {
                            crash_reason = Some((
                                None,
                                format!(
                                    "Tempo limite de inicialização ({startup_timeout_secs}s) esgotado aguardando /health."
                                ),
                            ));
                        }
                    }
                }

                let Some((exit_code, reason)) = crash_reason else {
                    break;
                };

                // Check shutdown or manual stop before starting recovery
                {
                    let guard = mgr.inner.read().await;
                    if guard.shutting_down || manual_stop.load(Ordering::SeqCst) {
                        break;
                    }
                }

                mgr.record_system_line(
                    &profile,
                    LogLevel::Error,
                    reason.clone(),
                    Some(ErrorCategory::ProcessExited),
                )
                .await;

                // Retry loop up to MAX_RESTART_ATTEMPTS (5)
                loop {
                    attempt += 1;
                    if attempt > MAX_RESTART_ATTEMPTS {
                        let alert = AppAlert {
                            id: Uuid::new_v4().to_string(),
                            kind: AlertKind::RestartExhausted,
                            profile_id: profile.id.clone(),
                            profile_name: profile.name.clone(),
                            port: profile.port,
                            timestamp_utc: Utc::now().to_rfc3339(),
                            title: format!(
                                "Falha permanente após {MAX_RESTART_ATTEMPTS} tentativas: {}",
                                profile.name
                            ),
                            message: reason.clone(),
                            guidance: Some(
                                "Verifique a tela Shell e os parâmetros do perfil antes de tentar novamente."
                                    .to_string(),
                            ),
                            suggested_context_size: None,
                            acknowledged: false,
                        };

                        {
                            let mut guard = mgr.inner.write().await;
                            guard.runtime_handles.remove(&profile.id);
                            if let Some(inst) = guard.instances.get_mut(&profile.id) {
                                inst.status = InstanceStatus::Error;
                                inst.pid = None;
                                inst.activated_at_utc = None;
                                inst.activated_at_epoch_ms = None;
                                inst.restart_attempt = MAX_RESTART_ATTEMPTS;
                                inst.last_exit_code = exit_code;
                                inst.last_error = Some(reason.clone());
                                inst.telemetry = None;
                                mgr.event_sink.emit_instance_state(inst);
                            }
                            guard.alerts.insert(0, alert.clone());
                            let _ = sync_runtime_file_locked(&guard);
                        }

                        mgr.event_sink.emit_alert(&alert);
                        mgr.event_sink
                            .notify_if_window_hidden(&alert.title, &alert.message);
                        mgr.event_sink.refresh_tray();
                        mgr.emit_current_vram().await;
                        return;
                    }

                    // Enter Restarting state (tentativa attempt de 5)
                    {
                        let mut guard = mgr.inner.write().await;
                        if let Some(inst) = guard.instances.get_mut(&profile.id) {
                            inst.status = InstanceStatus::Restarting;
                            inst.pid = None;
                            inst.activated_at_utc = None;
                            inst.activated_at_epoch_ms = None;
                            inst.restart_attempt = attempt;
                            inst.last_exit_code = exit_code;
                            inst.last_error = Some(reason.clone());
                            inst.telemetry = None;
                            mgr.event_sink.emit_instance_state(inst);
                        }
                        let _ = sync_runtime_file_locked(&guard);
                    }
                    mgr.event_sink.refresh_tray();
                    mgr.record_system_line(
                        &profile,
                        LogLevel::Warn,
                        format!(
                            "Reinício automático em andamento: tentativa {attempt} de {MAX_RESTART_ATTEMPTS}."
                        ),
                        None,
                    )
                    .await;

                    // Wait exponential backoff (or pause/skip)
                    let mult = 1u64 << (attempt - 1).min(4);
                    let delay = Duration::from_millis(mgr.backoff_base_ms.saturating_mul(mult));
                    tokio::select! {
                        _ = tokio::time::sleep(delay) => {}
                        _ = skip_backoff.notified() => {}
                    }

                    // Respect pause if user paused auto-restart
                    loop {
                        if manual_stop.load(Ordering::SeqCst) {
                            return;
                        }
                        let (paused, shutting_down) = {
                            let g = mgr.inner.read().await;
                            (
                                g.instances
                                    .get(&profile.id)
                                    .map(|i| i.auto_restart_paused)
                                    .unwrap_or(false),
                                g.shutting_down,
                            )
                        };
                        if shutting_down || manual_stop.load(Ordering::SeqCst) {
                            return;
                        }
                        if !paused {
                            break;
                        }
                        skip_backoff.notified().await;
                    }

                    // Re-validate files, port, config uniqueness & VRAM guard before retry spawn
                    let precheck = {
                        let mut guard = mgr.inner.write().await;
                        let latest_profile = guard
                            .profiles
                            .iter()
                            .find(|p| p.id == profile.id)
                            .cloned()
                            .unwrap_or_else(|| profile.clone());

                        let model_size_res =
                            latest_profile.validate_for_activation(&guard.profiles);
                        match model_size_res {
                            Ok(ms) => match mgr.validate_runtime_guards_locked(
                                &guard,
                                &latest_profile,
                                ms,
                            ) {
                                Ok(_) => {
                                    guard.generation_counter += 1;
                                    Ok((latest_profile, guard.generation_counter, ms))
                                }
                                Err(e) => Err(e.message),
                            },
                            Err(e) => Err(e.message),
                        }
                    };

                    match precheck {
                        Ok((latest_profile, new_gen, model_size)) => {
                            let cmd = latest_profile.build_command_preview();
                            match spawn_llama_process(&cmd.executable, &cmd.args) {
                                Ok(spawned) => {
                                    generation = new_gen;
                                    job = Arc::new(spawned.job);
                                    let pid = spawned.pid;
                                    let creation_time = spawned.creation_time;
                                    let mut next_child = spawned.child;
                                    let stdout = next_child.stdout.take();
                                    let stderr = next_child.stderr.take();

                                    {
                                        let mut guard = mgr.inner.write().await;
                                        manual_stop = Arc::new(AtomicBool::new(false));
                                        skip_backoff = Arc::new(Notify::new());
                                        guard.runtime_handles.insert(
                                            latest_profile.id.clone(),
                                            RuntimeHandle {
                                                generation,
                                                job: Some(Arc::clone(&job)),
                                                pid,
                                                creation_time,
                                                manual_stop: Arc::clone(&manual_stop),
                                                skip_backoff: Arc::clone(&skip_backoff),
                                            },
                                        );
                                        if let Some(inst) =
                                            guard.instances.get_mut(&latest_profile.id)
                                        {
                                            inst.pid = Some(pid);
                                            inst.model_size_bytes = Some(model_size);
                                            mgr.event_sink.emit_instance_state(inst);
                                        }
                                        let _ = sync_runtime_file_locked(&guard);
                                    }

                                    mgr.spawn_io_readers(&latest_profile, stdout, stderr);
                                    *active_child.lock().await = Some(next_child);
                                    break;
                                }
                                Err(e) => {
                                    mgr.record_system_line(
                                        &latest_profile,
                                        LogLevel::Error,
                                        format!(
                                            "Tentativa {attempt} falhou ao iniciar: {}",
                                            e.message
                                        ),
                                        None,
                                    )
                                    .await;
                                }
                            }
                        }
                        Err(block_msg) => {
                            mgr.record_system_line(
                                &profile,
                                LogLevel::Error,
                                format!("Tentativa {attempt} bloqueada: {block_msg}"),
                                None,
                            )
                            .await;
                        }
                    }
                }
            }
        });
    }

    async fn emit_current_vram(&self) {
        let status = self.get_vram_status().await;
        self.event_sink.emit_vram_updated(&VramUpdatedPayload {
            vram: status.vram,
            vram_error: status.vram_error,
            host_stats: status.host_stats,
        });
    }
}

fn stopped_state_for(profile: &Profile) -> InstanceState {
    InstanceState {
        profile_id: profile.id.clone(),
        profile_name: profile.name.clone(),
        processing_mode: profile.processing_mode,
        port: profile.port,
        status: InstanceStatus::Stopped,
        activated_at_utc: None,
        activated_at_epoch_ms: None,
        restart_attempt: 0,
        max_restart_attempts: MAX_RESTART_ATTEMPTS,
        last_exit_code: None,
        last_error: None,
        pid: None,
        model_size_bytes: None,
        vram_snapshot: None,
        reattached: false,
        auto_restart_paused: false,
        telemetry: None,
    }
}

fn is_busy_status(status: InstanceStatus) -> bool {
    matches!(
        status,
        InstanceStatus::Starting
            | InstanceStatus::Active
            | InstanceStatus::Restarting
            | InstanceStatus::Stopping
    )
}

fn persist_locked(guard: &ManagerInner) -> Result<(), ApiError> {
    let cfg = PersistedConfig {
        schema_version: guard.settings.schema_version,
        settings: guard.settings.clone(),
        profiles: guard.profiles.clone(),
    };
    save_config(&guard.paths, &cfg)
}

fn sync_runtime_file_locked(guard: &ManagerInner) -> Result<(), ApiError> {
    let records: Vec<RuntimeInstanceRecord> = guard
        .runtime_handles
        .iter()
        .filter_map(|(profile_id, handle)| {
            let inst = guard.instances.get(profile_id)?;
            Some(RuntimeInstanceRecord {
                profile_id: profile_id.clone(),
                profile_name: inst.profile_name.clone(),
                pid: handle.pid,
                process_creation_time: handle.creation_time,
                port: inst.port,
                started_at_utc: inst
                    .activated_at_utc
                    .clone()
                    .unwrap_or_else(|| Utc::now().to_rfc3339()),
            })
        })
        .collect();
    save_runtime_records(&guard.paths, &records)
}
