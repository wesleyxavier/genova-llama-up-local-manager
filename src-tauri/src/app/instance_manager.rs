use crate::app::events::{
    EventSink, InstanceState, InstanceStatus, OrphanInstanceInfo, TelemetryUpdatedPayload,
    VramUpdatedPayload,
};
use crate::domain::config::{ApiError, ApiErrorCode, AppSettings};
use crate::domain::log_classifier::{
    classify_line, AlertKind, AppAlert, ErrorCategory, LogLevel, ShellLine, ShellStream,
};
use crate::domain::memory_estimator::{
    estimate_profile_memory as calc_profile_memory, estimate_saved_profile_memory, MemoryEstimate,
    MemoryEstimateStatus,
};
use crate::domain::profile::{
    generate_unique_slug, CommandPreview, ProcessingMode, Profile, ProfileInput, ProfileRole,
    DEFAULT_PROFILE_ID,
};
use crate::domain::vram::{HostSystemStats, InstanceMemoryUsage, VramProvider, VramSnapshot};
use crate::infra::health_probe::{EraseSlotResult, HealthCheckResult, HealthProbe};
use crate::infra::nvml_vram::{
    read_gpu_process_vram_map, read_host_system_stats, read_process_ram_map,
};
use crate::infra::port_probe::{PortChecker, PortOwnerInfo, PortOwnerProbe, WindowsPortOwnerProbe};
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
use serde_json::json;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::{Mutex, Notify, RwLock};
use uuid::Uuid;

pub const MAX_RESTART_ATTEMPTS: u8 = 5;
const IN_MEMORY_SHELL_LIMIT: usize = 2000;

pub trait RamProvider: Send + Sync {
    fn read_host_stats(&self) -> HostSystemStats;
}

pub struct SysinfoRamProvider;

impl RamProvider for SysinfoRamProvider {
    fn read_host_stats(&self) -> HostSystemStats {
        read_host_system_stats()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VramStatusResponse {
    pub vram: Option<VramSnapshot>,
    pub vram_error: Option<String>,
    pub host_stats: HostSystemStats,
    pub instance_memory: Vec<InstanceMemoryUsage>,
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
    last_vram_snapshot: Option<VramSnapshot>,
    last_host_stats: Option<HostSystemStats>,
}

pub struct InstanceManager {
    inner: Arc<RwLock<ManagerInner>>,
    vram_provider: Arc<dyn VramProvider>,
    port_checker: Arc<dyn PortChecker>,
    port_owner_probe: Arc<dyn PortOwnerProbe>,
    ram_provider: Arc<dyn RamProvider>,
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
        Self::with_dependencies(
            paths,
            vram_provider,
            port_checker,
            Arc::new(WindowsPortOwnerProbe),
            Arc::new(SysinfoRamProvider),
            health_probe,
            event_sink,
            backoff_base_ms,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn with_dependencies(
        paths: StoragePaths,
        vram_provider: Arc<dyn VramProvider>,
        port_checker: Arc<dyn PortChecker>,
        port_owner_probe: Arc<dyn PortOwnerProbe>,
        ram_provider: Arc<dyn RamProvider>,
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
            last_vram_snapshot: None,
            last_host_stats: None,
        };

        Ok(Arc::new(Self {
            inner: Arc::new(RwLock::new(inner)),
            vram_provider,
            port_checker,
            port_owner_probe,
            ram_provider,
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
        let profile =
            Profile::from_input(Uuid::new_v4().to_string(), false, input, &guard.profiles);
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
            slug: generate_unique_slug(&new_name, None, &guard.profiles),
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

        let current = guard.profiles[existing_idx].clone();
        let keep_default_name = current.is_default && input.name.trim().is_empty();
        let mut updated = Profile::from_input(
            current.id.clone(),
            current.is_default,
            input,
            &guard.profiles,
        );
        if keep_default_name {
            updated.name = current.name;
            updated.slug = current.slug;
        }
        updated.created_at_utc = current.created_at_utc;

        updated.validate_fields(&guard.profiles)?;
        guard.profiles[existing_idx] = updated.clone();
        if let Some(inst) = guard.instances.get_mut(id) {
            inst.profile_name = updated.name.clone();
            inst.role = updated.role;
            inst.slug = updated.slug.clone();
            inst.processing_mode = updated.processing_mode;
            inst.port = updated.port;
            inst.context_size = updated.context_size;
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
        let global_exe = self
            .inner
            .try_read()
            .map(|g| g.settings.global_executable_path.clone())
            .unwrap_or_default();
        let temp = Profile::from_input("preview".into(), false, input, &[]);
        temp.build_command_preview(&global_exe)
    }

    pub async fn suggest_next_port(&self, role: ProfileRole) -> u16 {
        let used_ports: HashSet<u16> = {
            let guard = self.inner.read().await;
            guard.profiles.iter().map(|p| p.port).collect()
        };
        let start = role.default_port();
        for port in (start..=u16::MAX).chain(1024..start) {
            if !used_ports.contains(&port)
                && self
                    .port_checker
                    .ensure_port_free("127.0.0.1", port)
                    .is_ok()
            {
                return port;
            }
        }
        start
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

    pub async fn estimate_profile_memory(&self, input: &ProfileInput) -> MemoryEstimate {
        let (vram_reserve_bytes, vram_tolerance_bytes) = {
            let guard = self.inner.read().await;
            (
                guard.settings.vram_context_reserve_bytes,
                guard.settings.vram_tolerance_bytes,
            )
        };
        let vram_free_bytes = self.vram_provider.read_vram().ok().map(|v| v.free_bytes);
        let ram_free_bytes = self.ram_provider.read_host_stats().sys_ram_free_bytes;
        calc_profile_memory(
            input,
            vram_free_bytes,
            ram_free_bytes,
            vram_reserve_bytes,
            vram_tolerance_bytes,
        )
    }

    pub async fn inspect_port_owner(&self, port: u16) -> Option<PortOwnerInfo> {
        let mut info = self.port_owner_probe.inspect_port_owner(port)?;
        let guard = self.inner.read().await;
        let managed = guard.runtime_handles.values().any(|h| h.pid == info.pid)
            || guard
                .instances
                .values()
                .any(|i| is_busy_status(i.status) && i.pid == Some(info.pid));
        info.is_managed = managed;
        Some(info)
    }

    pub async fn cached_memory_summary(&self) -> (Option<VramSnapshot>, Option<HostSystemStats>) {
        let guard = self.inner.read().await;
        (
            guard.last_vram_snapshot.clone(),
            guard.last_host_stats.clone(),
        )
    }

    pub fn cached_memory_summary_nonblocking(
        &self,
    ) -> (Option<VramSnapshot>, Option<HostSystemStats>) {
        match self.inner.try_read() {
            Ok(guard) => (
                guard.last_vram_snapshot.clone(),
                guard.last_host_stats.clone(),
            ),
            Err(_) => (None, None),
        }
    }

    pub async fn get_vram_status(&self) -> VramStatusResponse {
        let host_stats = self.ram_provider.read_host_stats();
        let (vram, vram_error) = match self.vram_provider.read_vram() {
            Ok(v) => (Some(v), None),
            Err(e) => (None, Some(e.message)),
        };

        let (active_snapshots, settings_reserve, settings_tolerance) = {
            let guard = self.inner.read().await;
            let active = guard
                .profiles
                .iter()
                .filter_map(|p| {
                    let inst = guard.instances.get(&p.id)?;
                    if is_busy_status(inst.status) {
                        Some((p.clone(), inst.pid))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            (
                active,
                guard.settings.vram_context_reserve_bytes,
                guard.settings.vram_tolerance_bytes,
            )
        };

        let pids: Vec<u32> = active_snapshots
            .iter()
            .filter_map(|(_, pid)| *pid)
            .collect();
        let gpu_vram_map = if pids.is_empty() {
            HashMap::new()
        } else {
            read_gpu_process_vram_map()
        };
        let ram_map = read_process_ram_map(&pids);
        let vram_free = vram.as_ref().map(|v| v.free_bytes);

        let mut instance_memory = Vec::with_capacity(active_snapshots.len());
        let mut updates: Vec<(String, u64, u64)> = Vec::with_capacity(active_snapshots.len());

        for (prof, pid_opt) in active_snapshots {
            let vram_bytes = if prof.processing_mode == ProcessingMode::CpuOnly {
                0
            } else {
                pid_opt
                    .and_then(|pid| gpu_vram_map.get(&pid).copied())
                    .unwrap_or_else(|| {
                        estimate_saved_profile_memory(
                            &prof,
                            vram_free,
                            host_stats.sys_ram_free_bytes,
                            settings_reserve,
                            settings_tolerance,
                        )
                        .vram_total_bytes
                    })
            };
            let ram_bytes = pid_opt
                .and_then(|pid| ram_map.get(&pid).copied())
                .unwrap_or(0);
            updates.push((prof.id.clone(), vram_bytes, ram_bytes));
            instance_memory.push(InstanceMemoryUsage {
                profile_id: prof.id,
                profile_name: prof.name,
                port: prof.port,
                pid: pid_opt,
                vram_bytes,
                ram_bytes,
            });
        }

        {
            let mut guard = self.inner.write().await;
            guard.last_vram_snapshot = vram.clone();
            guard.last_host_stats = Some(host_stats.clone());
            for (id, v_bytes, r_bytes) in updates {
                if let Some(inst) = guard.instances.get_mut(&id) {
                    inst.vram_used_bytes = Some(v_bytes);
                    inst.ram_used_bytes = Some(r_bytes);
                }
            }
        }

        VramStatusResponse {
            vram,
            vram_error,
            host_stats,
            instance_memory,
        }
    }

    pub async fn start_instance(
        self: &Arc<Self>,
        profile_id: &str,
        force_replace_principal: bool,
    ) -> Result<InstanceState, ApiError> {
        let replace_principal_id: Option<(String, u16)> = {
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

            if profile.role == ProfileRole::Principal {
                let active_principal = guard
                    .instances
                    .values()
                    .find(|inst| {
                        inst.profile_id != profile.id
                            && is_busy_status(inst.status)
                            && inst.role == ProfileRole::Principal
                    })
                    .map(|inst| {
                        (
                            inst.profile_id.clone(),
                            inst.profile_name.clone(),
                            inst.port,
                        )
                    });

                if let Some((active_id, active_name, active_port)) = active_principal {
                    if !force_replace_principal {
                        let mut details = HashMap::new();
                        details.insert("active_profile_id".into(), json!(active_id));
                        details.insert("active_profile_name".into(), json!(active_name));
                        details.insert("port".into(), json!(active_port));
                        return Err(ApiError::new(
                            ApiErrorCode::PrincipalAlreadyActive,
                            format!(
                                "O perfil Principal '{}' (porta {}) já está ativo.",
                                active_name, active_port
                            ),
                        )
                        .with_details(details));
                    }

                    // Validate target profile BEFORE stopping current active Principal
                    let _ = profile.validate_for_activation(
                        &guard.profiles,
                        &guard.settings.global_executable_path,
                    )?;
                    let _ = self.validate_runtime_guards_locked(
                        &mut guard,
                        &profile,
                        Some(&active_id),
                        false,
                    )?;
                    Some((active_id, active_port))
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some((active_id, active_port)) = replace_principal_id {
            let _ = self.stop_instance(&active_id).await?;
            let target_port = {
                let guard = self.inner.read().await;
                guard
                    .profiles
                    .iter()
                    .find(|p| p.id == profile_id)
                    .map(|p| (p.host.clone(), p.port))
            };
            if let Some((host, port)) = target_port {
                if port == active_port {
                    for _ in 0..10 {
                        if self.port_checker.ensure_port_free(&host, port).is_ok() {
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
            }
        }

        let (
            profile,
            model_size_bytes,
            guard_outcome,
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

            let model_size_bytes = profile
                .validate_for_activation(&guard.profiles, &guard.settings.global_executable_path)?;
            let guard_outcome =
                self.validate_runtime_guards_locked(&mut guard, &profile, None, true)?;

            guard.generation_counter += 1;
            let generation = guard.generation_counter;
            let cmd_preview = profile.build_command_preview(&guard.settings.global_executable_path);
            let startup_timeout_secs = guard.settings.startup_timeout_secs;
            let manual_stop = Arc::new(AtomicBool::new(false));
            let skip_backoff = Arc::new(Notify::new());

            let state = InstanceState {
                profile_id: profile.id.clone(),
                profile_name: profile.name.clone(),
                role: profile.role,
                slug: profile.slug.clone(),
                processing_mode: profile.processing_mode,
                port: profile.port,
                context_size: profile.context_size,
                status: InstanceStatus::Starting,
                activated_at_utc: None,
                activated_at_epoch_ms: None,
                restart_attempt: 0,
                max_restart_attempts: MAX_RESTART_ATTEMPTS,
                last_exit_code: None,
                last_error: None,
                pid: None,
                model_size_bytes: Some(model_size_bytes),
                vram_snapshot: guard_outcome.vram_snapshot.clone(),
                reattached: false,
                auto_restart_paused: false,
                telemetry: None,
                memory_warning: guard_outcome.memory_warning.clone(),
                external_port_owner: None,
                ram_used_bytes: None,
                vram_used_bytes: None,
            };
            guard.instances.insert(profile.id.clone(), state.clone());
            self.event_sink.emit_instance_state(&state);
            self.event_sink.refresh_tray();

            (
                profile,
                model_size_bytes,
                guard_outcome,
                generation,
                cmd_preview,
                startup_timeout_secs,
                manual_stop,
                skip_backoff,
            )
        };

        if let Some(alert) = guard_outcome.vram_alert {
            self.event_sink.emit_alert(&alert);
        }
        if let Some(ref warning_msg) = guard_outcome.memory_warning {
            self.record_system_line(&profile, LogLevel::Warn, warning_msg.clone(), None)
                .await;
        }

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
                inst.vram_snapshot = guard_outcome.vram_snapshot;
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
            inst.memory_warning = None;
            inst.external_port_owner = None;
            inst.ram_used_bytes = None;
            inst.vram_used_bytes = None;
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
        self.start_instance(profile_id, false).await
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
            inst.memory_warning = None;
            inst.external_port_owner = None;
            inst.ram_used_bytes = None;
            inst.vram_used_bytes = None;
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
            return self.start_instance(profile_id, false).await;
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
        let (candidate, was_busy, global_exe, settings_reserve, settings_tolerance) = {
            let guard = self.inner.read().await;
            let existing = guard
                .profiles
                .iter()
                .find(|p| p.id == profile_id)
                .cloned()
                .ok_or_else(|| {
                    ApiError::new(ApiErrorCode::ProfileNotFound, "Perfil não encontrado.")
                })?;

            let mut candidate = existing;
            candidate.context_size = new_context_size;
            candidate.updated_at_utc = Utc::now().to_rfc3339();
            candidate
                .validate_for_activation(&guard.profiles, &guard.settings.global_executable_path)?;

            let target_key =
                candidate.canonical_config_key_with_global(&guard.settings.global_executable_path);
            for (other_id, inst) in &guard.instances {
                if other_id != profile_id && is_busy_status(inst.status) {
                    if let Some(other_prof) = guard.profiles.iter().find(|p| p.id == *other_id) {
                        if other_prof.canonical_config_key_with_global(
                            &guard.settings.global_executable_path,
                        ) == target_key
                        {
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

            let was_busy = guard
                .instances
                .get(profile_id)
                .map(|i| is_busy_status(i.status))
                .unwrap_or(false);

            (
                candidate,
                was_busy,
                guard.settings.global_executable_path.clone(),
                guard.settings.vram_context_reserve_bytes,
                guard.settings.vram_tolerance_bytes,
            )
        };

        let _ = global_exe;
        let vram_free_bytes = self.vram_provider.read_vram().ok().map(|v| v.free_bytes);
        let ram_free_bytes = self.ram_provider.read_host_stats().sys_ram_free_bytes;
        let estimate = estimate_saved_profile_memory(
            &candidate,
            vram_free_bytes,
            ram_free_bytes,
            settings_reserve,
            settings_tolerance,
        );
        if let Some(ram_err) = estimate.to_ram_insufficient_error() {
            return Err(ram_err);
        }

        if was_busy {
            let _ = self.stop_instance(profile_id).await?;
            for _ in 0..10 {
                if self
                    .port_checker
                    .ensure_port_free(&candidate.host, candidate.port)
                    .is_ok()
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }

        {
            let mut guard = self.inner.write().await;
            let idx = guard
                .profiles
                .iter()
                .position(|p| p.id == profile_id)
                .ok_or_else(|| {
                    ApiError::new(ApiErrorCode::ProfileNotFound, "Perfil não encontrado.")
                })?;
            guard.profiles[idx] = candidate;
            if let Some(inst) = guard.instances.get_mut(profile_id) {
                inst.context_size = new_context_size;
            }
            persist_locked(&guard)?;
        }

        self.start_instance(profile_id, false).await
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

    pub async fn scan_orphans_on_startup(self: &Arc<Self>) -> Vec<OrphanInstanceInfo> {
        let (records, paths, start_with_app_ids) = {
            let guard = self.inner.read().await;
            let auto_ids: HashSet<String> = guard
                .profiles
                .iter()
                .filter(|p| p.start_with_app)
                .map(|p| p.id.clone())
                .collect();
            (
                load_runtime_records(&guard.paths),
                guard.paths.clone(),
                auto_ids,
            )
        };

        let mut alive = Vec::new();
        let mut alive_records = HashMap::new();
        let mut auto_reattach_records = Vec::new();

        for rec in records {
            if is_process_alive_with_creation_time(rec.pid, rec.process_creation_time) {
                if start_with_app_ids.contains(&rec.profile_id) {
                    auto_reattach_records.push(rec);
                } else {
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
        }

        if !auto_reattach_records.is_empty() {
            let mut guard = self.inner.write().await;
            for rec in auto_reattach_records {
                let state = self.reattach_orphan_locked(&mut guard, rec);
                self.event_sink.emit_instance_state(&state);
            }
            if alive.is_empty() {
                let _ = sync_runtime_file_locked(&guard);
            }
            self.event_sink.refresh_tray();
        } else if alive.is_empty() {
            let _ = save_runtime_records(&paths, &[]);
        }

        if !alive.is_empty() {
            let mut guard = self.inner.write().await;
            guard.orphans = alive.clone();
            guard.orphan_records = alive_records;
            self.event_sink.emit_orphans_found(&alive);
        }

        alive
    }

    pub async fn start_autostart_profiles(self: &Arc<Self>) {
        let profile_ids: Vec<String> = {
            let guard = self.inner.read().await;
            guard
                .profiles
                .iter()
                .filter(|p| p.start_with_app)
                .map(|p| p.id.clone())
                .collect()
        };

        for profile_id in profile_ids {
            let (already_busy, is_orphan) = {
                let guard = self.inner.read().await;
                let busy = guard
                    .instances
                    .get(&profile_id)
                    .map(|i| is_busy_status(i.status))
                    .unwrap_or(false);
                let orphan = guard.orphan_records.contains_key(&profile_id);
                (busy, orphan)
            };
            if already_busy || is_orphan {
                continue;
            }

            if let Err(err) = self.start_instance(&profile_id, false).await {
                tracing::warn!(
                    profile_id = %profile_id,
                    error = %err.message,
                    "Falha na auto-subida de perfil start_with_app"
                );
                let profile_opt = {
                    let mut guard = self.inner.write().await;
                    if let Some(inst) = guard.instances.get_mut(&profile_id) {
                        inst.status = InstanceStatus::Error;
                        inst.last_error = Some(err.message.clone());
                        self.event_sink.emit_instance_state(inst);
                    }
                    guard.profiles.iter().find(|p| p.id == profile_id).cloned()
                };
                if let Some(profile) = profile_opt {
                    self.record_system_line(
                        &profile,
                        LogLevel::Error,
                        format!("Falha ao iniciar automaticamente: {}", err.message),
                        None,
                    )
                    .await;
                }
                self.event_sink.refresh_tray();
            }
        }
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
                let profile_opt = guard.profiles.iter().find(|p| p.id == profile_id);
                let state =
                    guard
                        .instances
                        .get(profile_id)
                        .cloned()
                        .unwrap_or_else(|| InstanceState {
                            profile_id: rec.profile_id.clone(),
                            profile_name: rec.profile_name.clone(),
                            role: profile_opt
                                .map(|p| p.role)
                                .unwrap_or(ProfileRole::Principal),
                            slug: profile_opt
                                .map(|p| p.slug.clone())
                                .unwrap_or_else(|| rec.profile_id.clone()),
                            processing_mode: profile_opt
                                .map(|p| p.processing_mode)
                                .unwrap_or(ProcessingMode::Gpu),
                            port: rec.port,
                            context_size: profile_opt.map(|p| p.context_size).unwrap_or(4096),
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
                            memory_warning: None,
                            external_port_owner: None,
                            ram_used_bytes: None,
                            vram_used_bytes: None,
                        });
                let _ = sync_runtime_file_locked(&guard);
                self.event_sink.emit_instance_state(&state);
                Ok(state)
            }
            OrphanAction::Reattach => {
                let state = {
                    let mut guard = self.inner.write().await;
                    let st = self.reattach_orphan_locked(&mut guard, rec);
                    let _ = sync_runtime_file_locked(&guard);
                    st
                };
                self.event_sink.emit_instance_state(&state);
                self.event_sink.refresh_tray();
                Ok(state)
            }
        }
    }

    fn reattach_orphan_locked(
        self: &Arc<Self>,
        guard: &mut ManagerInner,
        rec: RuntimeInstanceRecord,
    ) -> InstanceState {
        let epoch_ms = DateTime::parse_from_rfc3339(&rec.started_at_utc)
            .map(|dt| u64::try_from(dt.timestamp_millis()).unwrap_or(0))
            .ok();
        guard.generation_counter += 1;
        let generation = guard.generation_counter;
        let manual_stop = Arc::new(AtomicBool::new(false));
        let skip_backoff = Arc::new(Notify::new());

        guard.runtime_handles.insert(
            rec.profile_id.clone(),
            RuntimeHandle {
                generation,
                job: None,
                pid: rec.pid,
                creation_time: rec.process_creation_time,
                manual_stop: Arc::clone(&manual_stop),
                skip_backoff,
            },
        );

        let profile_opt = guard
            .profiles
            .iter()
            .find(|p| p.id == rec.profile_id)
            .cloned();
        let state = {
            let entry = guard
                .instances
                .entry(rec.profile_id.clone())
                .or_insert_with(|| InstanceState {
                    profile_id: rec.profile_id.clone(),
                    profile_name: rec.profile_name.clone(),
                    role: profile_opt
                        .as_ref()
                        .map(|p| p.role)
                        .unwrap_or(ProfileRole::Principal),
                    slug: profile_opt
                        .as_ref()
                        .map(|p| p.slug.clone())
                        .unwrap_or_else(|| rec.profile_id.clone()),
                    processing_mode: profile_opt
                        .as_ref()
                        .map(|p| p.processing_mode)
                        .unwrap_or(ProcessingMode::Gpu),
                    port: rec.port,
                    context_size: profile_opt.as_ref().map(|p| p.context_size).unwrap_or(4096),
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
                    memory_warning: None,
                    external_port_owner: None,
                    ram_used_bytes: None,
                    vram_used_bytes: None,
                });
            entry.status = InstanceStatus::Active;
            entry.pid = Some(rec.pid);
            entry.port = rec.port;
            entry.activated_at_utc = Some(rec.started_at_utc.clone());
            entry.activated_at_epoch_ms = epoch_ms;
            entry.reattached = true;
            entry.external_port_owner = None;
            entry.clone()
        };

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
                        inst.ram_used_bytes = None;
                        inst.vram_used_bytes = None;
                        inst.last_error = Some("Instância reassumida encerrou.".into());
                        mgr.event_sink.emit_instance_state(inst);
                    }
                    let _ = sync_runtime_file_locked(&g);
                    mgr.event_sink.refresh_tray();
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

        state
    }

    // -----------------------------------------------------------------------
    // Internal Helpers & Supervisors
    // -----------------------------------------------------------------------

    fn validate_runtime_guards_locked(
        &self,
        guard: &mut ManagerInner,
        profile: &Profile,
        ignoring_profile_id: Option<&str>,
        commit_alerts: bool,
    ) -> Result<RuntimeGuardOutcome, ApiError> {
        // 1. Canonical config uniqueness (FR-010)
        let global_exe = &guard.settings.global_executable_path;
        let target_key = profile.canonical_config_key_with_global(global_exe);
        for (other_id, inst) in &guard.instances {
            if other_id != &profile.id
                && Some(other_id.as_str()) != ignoring_profile_id
                && is_busy_status(inst.status)
            {
                if let Some(other_prof) = guard.profiles.iter().find(|p| p.id == *other_id) {
                    if other_prof.canonical_config_key_with_global(global_exe) == target_key {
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
            if other_id != &profile.id
                && Some(other_id.as_str()) != ignoring_profile_id
                && is_busy_status(inst.status)
                && inst.port == profile.port
            {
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

        let ignoring_owns_same_port = ignoring_profile_id
            .and_then(|ign| guard.instances.get(ign))
            .map(|inst| is_busy_status(inst.status) && inst.port == profile.port)
            .unwrap_or(false);

        if !ignoring_owns_same_port {
            if let Err(port_err) = self
                .port_checker
                .ensure_port_free(&profile.host, profile.port)
            {
                if let Some(mut owner) = self.port_owner_probe.inspect_port_owner(profile.port) {
                    let managed_by_other = guard.runtime_handles.iter().any(|(id, h)| {
                        id != &profile.id
                            && Some(id.as_str()) != ignoring_profile_id
                            && h.pid == owner.pid
                    }) || guard.instances.iter().any(|(id, inst)| {
                        id != &profile.id
                            && Some(id.as_str()) != ignoring_profile_id
                            && is_busy_status(inst.status)
                            && inst.pid == Some(owner.pid)
                    });

                    if managed_by_other {
                        owner.is_managed = true;
                        return Err(ApiError {
                            code: ApiErrorCode::PortInUse,
                            field: Some("port".into()),
                            message: format!(
                                "A porta {} já está em uso por outra instância gerenciada (PID {}).",
                                owner.port, owner.pid
                            ),
                            details: None,
                        });
                    }

                    owner.is_managed = false;
                    if let Some(inst) = guard.instances.get_mut(&profile.id) {
                        inst.external_port_owner = Some(owner.clone());
                        self.event_sink.emit_instance_state(inst);
                    }
                    let mut details = HashMap::new();
                    details.insert("port".into(), json!(owner.port));
                    details.insert("pid".into(), json!(owner.pid));
                    details.insert("process_name".into(), json!(owner.process_name));
                    return Err(ApiError {
                        code: ApiErrorCode::PortInUseExternal,
                        field: Some("port".into()),
                        message: format!(
                            "Porta {} em uso por outro processo: {} (PID {}).",
                            owner.port, owner.process_name, owner.pid
                        ),
                        details: Some(details),
                    });
                }
                return Err(port_err);
            }
        }

        if let Some(inst) = guard.instances.get_mut(&profile.id) {
            inst.external_port_owner = None;
        }

        // 3. Memory estimator: RAM blocking + VRAM non-blocking warning (FR-012 / FR-013)
        let vram_snapshot = self.vram_provider.read_vram().ok();
        let host_stats = self.ram_provider.read_host_stats();
        let estimate = estimate_saved_profile_memory(
            profile,
            vram_snapshot.as_ref().map(|v| v.free_bytes),
            host_stats.sys_ram_free_bytes,
            guard.settings.vram_context_reserve_bytes,
            guard.settings.vram_tolerance_bytes,
        );

        if let Some(ram_err) = estimate.to_ram_insufficient_error() {
            return Err(ram_err);
        }

        let (memory_warning, vram_alert) = match estimate.status {
            MemoryEstimateStatus::VramLowWarning => {
                let msg = estimate
                    .message
                    .clone()
                    .unwrap_or_else(|| "Pouca VRAM disponível (aviso).".to_string());
                let alert = AppAlert {
                    id: Uuid::new_v4().to_string(),
                    kind: AlertKind::VramBlocked,
                    profile_id: profile.id.clone(),
                    profile_name: profile.name.clone(),
                    port: profile.port,
                    timestamp_utc: Utc::now().to_rfc3339(),
                    title: format!("Pouca VRAM disponível: {}", profile.name),
                    message: format!(
                        "{} — A instância '{}' (porta {}) foi iniciada mesmo assim.",
                        msg, profile.name, profile.port
                    ),
                    guidance: Some(
                        "Se ocorrer lentidão ou OOM, reduza o contexto, use modo Híbrido ou pare outra instância."
                            .to_string(),
                    ),
                    suggested_context_size: None,
                    acknowledged: false,
                };
                (Some(msg), Some(alert))
            }
            MemoryEstimateStatus::VramUnavailableWarning => {
                let msg = estimate
                    .message
                    .clone()
                    .unwrap_or_else(|| "Leitura de VRAM indisponível (aviso).".to_string());
                let alert = AppAlert {
                    id: Uuid::new_v4().to_string(),
                    kind: AlertKind::VramBlocked,
                    profile_id: profile.id.clone(),
                    profile_name: profile.name.clone(),
                    port: profile.port,
                    timestamp_utc: Utc::now().to_rfc3339(),
                    title: format!("Leitura de VRAM indisponível: {}", profile.name),
                    message: format!(
                        "Não foi possível ler a VRAM da GPU via NVML ao iniciar '{}' (porta {}).",
                        profile.name, profile.port
                    ),
                    guidance: Some(
                        "Verifique o driver NVIDIA/NVML ou monitore o uso de memória na tela Shell."
                            .to_string(),
                    ),
                    suggested_context_size: None,
                    acknowledged: false,
                };
                (Some(msg), Some(alert))
            }
            MemoryEstimateStatus::Ok | MemoryEstimateStatus::RamInsufficient => (None, None),
        };

        if commit_alerts {
            if let Some(ref alert) = vram_alert {
                guard.alerts.insert(0, alert.clone());
                if guard.alerts.len() > 100 {
                    guard.alerts.truncate(100);
                }
            }
        }

        Ok(RuntimeGuardOutcome {
            vram_snapshot,
            memory_warning,
            vram_alert,
        })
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
                                inst.ram_used_bytes = None;
                                inst.vram_used_bytes = None;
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
                            inst.ram_used_bytes = None;
                            inst.vram_used_bytes = None;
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

                    // Re-validate files, port, config uniqueness & memory guard before retry spawn
                    let precheck = {
                        let mut guard = mgr.inner.write().await;
                        let latest_profile = guard
                            .profiles
                            .iter()
                            .find(|p| p.id == profile.id)
                            .cloned()
                            .unwrap_or_else(|| profile.clone());

                        let model_size_res = latest_profile.validate_for_activation(
                            &guard.profiles,
                            &guard.settings.global_executable_path,
                        );
                        match model_size_res {
                            Ok(ms) => match mgr.validate_runtime_guards_locked(
                                &mut guard,
                                &latest_profile,
                                None,
                                true,
                            ) {
                                Ok(outcome) => {
                                    guard.generation_counter += 1;
                                    Ok((
                                        latest_profile,
                                        guard.generation_counter,
                                        ms,
                                        guard.settings.global_executable_path.clone(),
                                        outcome,
                                    ))
                                }
                                Err(e) => Err(e.message),
                            },
                            Err(e) => Err(e.message),
                        }
                    };

                    match precheck {
                        Ok((latest_profile, new_gen, model_size, global_exe, outcome)) => {
                            if let Some(ref alert) = outcome.vram_alert {
                                mgr.event_sink.emit_alert(alert);
                            }
                            if let Some(ref warning_msg) = outcome.memory_warning {
                                mgr.record_system_line(
                                    &latest_profile,
                                    LogLevel::Warn,
                                    warning_msg.clone(),
                                    None,
                                )
                                .await;
                            }
                            let cmd = latest_profile.build_command_preview(&global_exe);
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
                                            inst.vram_snapshot = outcome.vram_snapshot;
                                            inst.memory_warning = outcome.memory_warning;
                                            inst.external_port_owner = None;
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
            instance_memory: status.instance_memory,
        });
    }
}

struct RuntimeGuardOutcome {
    vram_snapshot: Option<VramSnapshot>,
    memory_warning: Option<String>,
    vram_alert: Option<AppAlert>,
}

fn stopped_state_for(profile: &Profile) -> InstanceState {
    InstanceState {
        profile_id: profile.id.clone(),
        profile_name: profile.name.clone(),
        role: profile.role,
        slug: profile.slug.clone(),
        processing_mode: profile.processing_mode,
        port: profile.port,
        context_size: profile.context_size,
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
        memory_warning: None,
        external_port_owner: None,
        ram_used_bytes: None,
        vram_used_bytes: None,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::profile::ProcessingMode;
    use crate::infra::health_probe::{BoxFuture, HealthCheckResult, InstanceTelemetry};
    use tempfile::TempDir;

    struct StubVramProvider;
    impl VramProvider for StubVramProvider {
        fn read_vram(&self) -> Result<VramSnapshot, ApiError> {
            Ok(VramSnapshot {
                gpu_name: "Test GPU".into(),
                total_bytes: 24 * 1024 * 1024 * 1024,
                used_bytes: 0,
                free_bytes: 24 * 1024 * 1024 * 1024,
                gpu_temperature_c: None,
                driver_version: None,
            })
        }
    }

    struct StubPortChecker {
        occupied_ports: Vec<u16>,
    }
    impl PortChecker for StubPortChecker {
        fn ensure_port_free(&self, _host: &str, port: u16) -> Result<(), ApiError> {
            if self.occupied_ports.contains(&port) {
                Err(ApiError {
                    code: ApiErrorCode::PortInUse,
                    field: Some("port".into()),
                    message: format!("Porta {port} ocupada"),
                    details: None,
                })
            } else {
                Ok(())
            }
        }
    }

    struct StubHealthProbe;
    impl HealthProbe for StubHealthProbe {
        fn check_health(&self, _port: u16) -> BoxFuture<'_, HealthCheckResult> {
            Box::pin(async {
                HealthCheckResult {
                    healthy: true,
                    http_status: Some(200),
                    raw_status: "ok".into(),
                    latency_ms: 1,
                }
            })
        }
        fn fetch_telemetry(&self, _port: u16) -> BoxFuture<'_, Option<InstanceTelemetry>> {
            Box::pin(async { None })
        }
        fn erase_slot(
            &self,
            _port: u16,
            slot_id: u16,
        ) -> BoxFuture<'_, Result<EraseSlotResult, ApiError>> {
            Box::pin(async move {
                Ok(EraseSlotResult {
                    id_slot: slot_id,
                    n_erased: 0,
                })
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

    fn make_test_manager(occupied_ports: Vec<u16>) -> (TempDir, Arc<InstanceManager>) {
        let dir = TempDir::new().unwrap();
        let paths = StoragePaths::from_base_dir(dir.path().to_path_buf());
        let mgr = InstanceManager::with_backoff_base_ms(
            paths,
            Arc::new(StubVramProvider),
            Arc::new(StubPortChecker { occupied_ports }),
            Arc::new(StubHealthProbe),
            Arc::new(NoopSink),
            10,
        )
        .unwrap();
        (dir, mgr)
    }

    fn sample_input(name: &str, role: ProfileRole, port: u16) -> ProfileInput {
        ProfileInput {
            slug: None,
            name: name.to_string(),
            role,
            start_with_app: false,
            processing_mode: ProcessingMode::CpuOnly,
            executable_path: None,
            model_path: "C:\\models\\test.gguf".to_string(),
            alias: None,
            moe_cache_mib: None,
            draft_model_path: None,
            draft_ngl: None,
            spec_type: None,
            spec_draft_n_max: None,
            mmproj_path: None,
            mmproj_cpu: false,
            context_size: 4096,
            parallel: None,
            fit: None,
            flash_attention: false,
            warmup: true,
            batch_size: None,
            ubatch_size: None,
            cache_type_k: None,
            cache_type_v: None,
            reasoning_budget: None,
            reasoning_preserve: None,
            temp: None,
            top_p: None,
            top_k: None,
            threads: None,
            seed: None,
            jinja: false,
            load_mode: None,
            pooling: None,
            host: "127.0.0.1".to_string(),
            allow_network_exposure: false,
            port,
            extra_args: Vec::new(),
        }
    }

    #[tokio::test]
    async fn suggest_next_port_uses_role_defaults_and_skips_used_and_occupied_ports() {
        let (_dir, mgr) = make_test_manager(vec![11438]);

        // Default profile occupies 11435 (Principal)
        assert_eq!(mgr.suggest_next_port(ProfileRole::Auxiliary).await, 11436);
        assert_eq!(mgr.suggest_next_port(ProfileRole::Embedding).await, 11437);
        // Next Principal skips 11435 (default profile) -> 11436
        assert_eq!(mgr.suggest_next_port(ProfileRole::Principal).await, 11436);

        // Add Auxiliary on 11436 and Embedding on 11437; 11438 is occupied by StubPortChecker
        mgr.create_profile(sample_input("Aux", ProfileRole::Auxiliary, 11436))
            .await
            .unwrap();
        mgr.create_profile(sample_input("Emb", ProfileRole::Embedding, 11437))
            .await
            .unwrap();

        assert_eq!(mgr.suggest_next_port(ProfileRole::Principal).await, 11439);
        assert_eq!(mgr.suggest_next_port(ProfileRole::Auxiliary).await, 11439);
        assert_eq!(mgr.suggest_next_port(ProfileRole::Embedding).await, 11439);
    }

    #[tokio::test]
    async fn preview_profile_command_uses_global_executable_path_fallback() {
        let (_dir, mgr) = make_test_manager(vec![]);
        let mut settings = mgr.get_settings().await;
        settings.global_executable_path = "C:\\llama\\llama-server.exe".to_string();
        mgr.update_settings(settings).await.unwrap();

        let preview_global =
            mgr.preview_profile_command(sample_input("Gemma 4", ProfileRole::Principal, 11438));
        assert_eq!(preview_global.executable, "C:\\llama\\llama-server.exe");

        let mut custom = sample_input("Gemma 4 Custom", ProfileRole::Principal, 11439);
        custom.executable_path = Some("C:\\custom\\llama-server.exe".to_string());
        let preview_custom = mgr.preview_profile_command(custom);
        assert_eq!(preview_custom.executable, "C:\\custom\\llama-server.exe");
    }

    #[tokio::test]
    async fn crud_generates_unique_slug_and_validates_updates() {
        let (_dir, mgr) = make_test_manager(vec![]);

        let created = mgr
            .create_profile(sample_input("Julia 1 BF16", ProfileRole::Auxiliary, 11436))
            .await
            .unwrap();
        assert_eq!(created.slug, "julia-1-bf16");

        let duplicated = mgr
            .duplicate_profile(&created.id, "Julia 1 BF16 Copy".into(), 11438)
            .await
            .unwrap();
        assert_eq!(duplicated.slug, "julia-1-bf16-copy");

        // Update with empty slug regenerates from new name without colliding with itself
        let mut update_input = sample_input("Julia 1 BF16", ProfileRole::Auxiliary, 11436);
        update_input.slug = None;
        let updated = mgr.update_profile(&created.id, update_input).await.unwrap();
        assert_eq!(updated.slug, "julia-1-bf16");

        // Duplicate slug from another profile fails validation
        let mut colliding_input = sample_input("Julia 2", ProfileRole::Auxiliary, 11439);
        colliding_input.slug = Some("julia-1-bf16".to_string());
        let err = mgr.create_profile(colliding_input).await.unwrap_err();
        assert_eq!(err.field.as_deref(), Some("slug"));
    }

    #[tokio::test]
    async fn validate_runtime_guards_uses_global_executable_in_canonical_key() {
        let (_dir, mgr) = make_test_manager(vec![]);
        let mut settings = mgr.get_settings().await;
        settings.global_executable_path = "C:\\llama\\llama-server.exe".to_string();
        mgr.update_settings(settings).await.unwrap();

        let p1 = mgr
            .create_profile(sample_input("P1", ProfileRole::Principal, 11440))
            .await
            .unwrap();
        let mut p2_input = sample_input("P2", ProfileRole::Principal, 11441);
        p2_input.executable_path = Some("C:\\llama\\llama-server.exe".to_string());
        let p2 = mgr.create_profile(p2_input).await.unwrap();

        let mut guard = mgr.inner.write().await;
        guard.instances.get_mut(&p1.id).unwrap().status = InstanceStatus::Active;

        let err = mgr
            .validate_runtime_guards_locked(&mut guard, &p2, None, true)
            .err()
            .unwrap();
        assert_eq!(err.code, ApiErrorCode::DuplicateActiveConfig);
    }

    struct ConfigurableVramProvider {
        result: Result<VramSnapshot, String>,
    }
    impl VramProvider for ConfigurableVramProvider {
        fn read_vram(&self) -> Result<VramSnapshot, ApiError> {
            match &self.result {
                Ok(v) => Ok(v.clone()),
                Err(msg) => Err(ApiError::new(ApiErrorCode::VramReadFailed, msg.clone())),
            }
        }
    }

    struct FixedRamProvider {
        free_bytes: u64,
    }
    impl RamProvider for FixedRamProvider {
        fn read_host_stats(&self) -> HostSystemStats {
            HostSystemStats {
                sys_ram_used_bytes: 8 * 1024 * 1024 * 1024,
                sys_ram_free_bytes: self.free_bytes,
                sys_ram_total_bytes: self.free_bytes + 8 * 1024 * 1024 * 1024,
                cpu_logical_cores: 8,
            }
        }
    }

    struct StubPortOwnerProbe {
        owners: HashMap<u16, PortOwnerInfo>,
    }
    impl PortOwnerProbe for StubPortOwnerProbe {
        fn inspect_port_owner(&self, port: u16) -> Option<PortOwnerInfo> {
            self.owners.get(&port).cloned()
        }
    }

    #[derive(Default)]
    struct RecordingTestSink {
        states: std::sync::Mutex<Vec<InstanceState>>,
        orphans: std::sync::Mutex<Vec<Vec<OrphanInstanceInfo>>>,
    }
    impl EventSink for RecordingTestSink {
        fn emit_instance_state(&self, state: &InstanceState) {
            self.states.lock().unwrap().push(state.clone());
        }
        fn emit_shell_line(&self, _line: &ShellLine) {}
        fn emit_alert(&self, _alert: &AppAlert) {}
        fn emit_vram_updated(&self, _payload: &VramUpdatedPayload) {}
        fn emit_telemetry_updated(&self, _payload: &TelemetryUpdatedPayload) {}
        fn emit_orphans_found(&self, orphans: &[OrphanInstanceInfo]) {
            self.orphans.lock().unwrap().push(orphans.to_vec());
        }
        fn notify_if_window_hidden(&self, _title: &str, _body: &str) {}
    }

    fn make_custom_manager(
        vram: Result<VramSnapshot, String>,
        free_ram: u64,
        occupied_ports: Vec<u16>,
        port_owners: HashMap<u16, PortOwnerInfo>,
    ) -> (TempDir, Arc<InstanceManager>, Arc<RecordingTestSink>) {
        let dir = TempDir::new().unwrap();
        let paths = StoragePaths::from_base_dir(dir.path().to_path_buf());
        let sink = Arc::new(RecordingTestSink::default());
        let mgr = InstanceManager::with_dependencies(
            paths,
            Arc::new(ConfigurableVramProvider { result: vram }),
            Arc::new(StubPortChecker { occupied_ports }),
            Arc::new(StubPortOwnerProbe {
                owners: port_owners,
            }),
            Arc::new(FixedRamProvider {
                free_bytes: free_ram,
            }),
            Arc::new(StubHealthProbe),
            sink.clone(),
            10,
        )
        .unwrap();
        (dir, mgr, sink)
    }

    fn create_temp_file(dir: &TempDir, name: &str, size_bytes: u64) -> String {
        let path = dir.path().join(name);
        let f = std::fs::File::create(&path).unwrap();
        f.set_len(size_bytes).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[tokio::test]
    async fn memory_estimator_vram_warnings_do_not_block_and_emit_vram_blocked_alert() {
        let gib = 1024 * 1024 * 1024;
        let low_vram = Ok(VramSnapshot {
            gpu_name: "RTX 3060".into(),
            total_bytes: 12 * gib,
            used_bytes: 11 * gib,
            free_bytes: gib, // below 2 GiB - 500 MiB effective reserve
            gpu_temperature_c: None,
            driver_version: None,
        });
        let (dir, mgr, _) = make_custom_manager(low_vram, 32 * gib, vec![], HashMap::new());
        let model = create_temp_file(&dir, "m.gguf", 512 * 1024 * 1024);

        let mut input = sample_input("GPU Warn", ProfileRole::Principal, 11440);
        input.processing_mode = ProcessingMode::Gpu;
        input.model_path = model.clone();

        let est = mgr.estimate_profile_memory(&input).await;
        assert_eq!(est.status, MemoryEstimateStatus::VramLowWarning);

        let prof = mgr.create_profile(input).await.unwrap();
        let outcome = {
            let mut guard = mgr.inner.write().await;
            mgr.validate_runtime_guards_locked(&mut guard, &prof, None, true)
                .unwrap()
        };
        assert!(outcome.memory_warning.is_some());
        let alert = outcome.vram_alert.expect("must emit vram_blocked alert");
        assert_eq!(alert.kind, AlertKind::VramBlocked);
        assert_eq!(mgr.list_alerts().await.len(), 1);

        // NVML failure also warns without blocking
        let (dir2, mgr2, _) =
            make_custom_manager(Err("NVML offline".into()), 32 * gib, vec![], HashMap::new());
        let model2 = create_temp_file(&dir2, "m2.gguf", 1024);
        let mut input2 = sample_input("GPU NoNvml", ProfileRole::Principal, 11441);
        input2.processing_mode = ProcessingMode::Gpu;
        input2.model_path = model2;
        let prof2 = mgr2.create_profile(input2).await.unwrap();
        let outcome2 = {
            let mut guard = mgr2.inner.write().await;
            mgr2.validate_runtime_guards_locked(&mut guard, &prof2, None, true)
                .unwrap()
        };
        assert!(outcome2.memory_warning.is_some());
        assert_eq!(outcome2.vram_alert.unwrap().kind, AlertKind::VramBlocked);
    }

    #[tokio::test]
    async fn memory_estimator_ram_insufficient_blocks_cpu_and_hybrid() {
        let gib = 1024 * 1024 * 1024;
        // Only 100 MiB RAM free
        let (dir, mgr, _) = make_custom_manager(
            Err("no gpu".into()),
            100 * 1024 * 1024,
            vec![],
            HashMap::new(),
        );
        let model = create_temp_file(&dir, "big_cpu.gguf", 2 * gib);
        let mut input = sample_input("CPU Heavy", ProfileRole::Principal, 11442);
        input.processing_mode = ProcessingMode::CpuOnly;
        input.model_path = model;
        let prof = mgr.create_profile(input).await.unwrap();

        let mut guard = mgr.inner.write().await;
        let err = mgr
            .validate_runtime_guards_locked(&mut guard, &prof, None, true)
            .err()
            .unwrap();
        assert_eq!(err.code, ApiErrorCode::RamInsufficient);
        assert!(err.details.is_some());
    }

    #[tokio::test]
    async fn external_port_owner_returns_port_in_use_external_and_inspects_managed() {
        let gib = 1024 * 1024 * 1024;
        let mut owners = HashMap::new();
        owners.insert(
            11435,
            PortOwnerInfo {
                port: 11435,
                pid: 4242,
                process_name: "llama-server.exe".into(),
                is_managed: false,
            },
        );
        let (_dir, mgr, sink) =
            make_custom_manager(Err("no gpu".into()), 32 * gib, vec![11435], owners);
        let inspected = mgr.inspect_port_owner(11435).await.unwrap();
        assert_eq!(inspected.pid, 4242);
        assert!(!inspected.is_managed);

        let default_prof = mgr
            .list_profiles()
            .await
            .into_iter()
            .find(|p| p.id == DEFAULT_PROFILE_ID)
            .unwrap();

        let err = {
            let mut guard = mgr.inner.write().await;
            mgr.validate_runtime_guards_locked(&mut guard, &default_prof, None, true)
                .err()
                .unwrap()
        };
        assert_eq!(err.code, ApiErrorCode::PortInUseExternal);
        let details = err.details.unwrap();
        assert_eq!(details.get("pid").and_then(|v| v.as_u64()), Some(4242));
        assert_eq!(
            details.get("process_name").and_then(|v| v.as_str()),
            Some("llama-server.exe")
        );

        let state = mgr
            .list_instances()
            .await
            .into_iter()
            .find(|i| i.profile_id == DEFAULT_PROFILE_ID)
            .unwrap();
        assert_eq!(state.external_port_owner.unwrap().pid, 4242);
        assert!(!sink.states.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn principal_exclusivity_blocks_without_force_and_preserves_current_when_target_invalid()
    {
        let gib = 1024 * 1024 * 1024;
        let (_dir, mgr, _) =
            make_custom_manager(Err("no gpu".into()), 32 * gib, vec![], HashMap::new());
        let p1 = mgr
            .create_profile(sample_input("Principal 1", ProfileRole::Principal, 11440))
            .await
            .unwrap();
        let p2 = mgr
            .create_profile(sample_input("Principal 2", ProfileRole::Principal, 11441))
            .await
            .unwrap();

        {
            let mut guard = mgr.inner.write().await;
            let inst = guard.instances.get_mut(&p1.id).unwrap();
            inst.status = InstanceStatus::Active;
            inst.pid = Some(9999);
        }

        // force_replace_principal = false -> PrincipalAlreadyActive
        let err = mgr.start_instance(&p2.id, false).await.unwrap_err();
        assert_eq!(err.code, ApiErrorCode::PrincipalAlreadyActive);
        let details = err.details.unwrap();
        assert_eq!(
            details.get("active_profile_id").and_then(|v| v.as_str()),
            Some(p1.id.as_str())
        );

        // force_replace_principal = true with invalid target (missing exe/model) -> p1 MUST stay Active!
        let err_force = mgr.start_instance(&p2.id, true).await.unwrap_err();
        assert_eq!(err_force.code, ApiErrorCode::FileNotFound);
        let p1_state = mgr
            .list_instances()
            .await
            .into_iter()
            .find(|i| i.profile_id == p1.id)
            .unwrap();
        assert_eq!(p1_state.status, InstanceStatus::Active);
    }

    #[tokio::test]
    async fn increase_context_validates_ram_before_stopping_active_instance() {
        let gib = 1024 * 1024 * 1024;
        // Free RAM = 256 MiB, model = 1 GiB -> RAM insufficient
        let (dir, mgr, _) = make_custom_manager(
            Err("no gpu".into()),
            256 * 1024 * 1024,
            vec![],
            HashMap::new(),
        );
        let exe = create_temp_file(&dir, "llama-server.exe", 64);
        let model = create_temp_file(&dir, "model.gguf", gib);
        let mut input = sample_input("Ctx Ram Guard", ProfileRole::Principal, 11440);
        input.executable_path = Some(exe);
        input.model_path = model;
        let prof = mgr.create_profile(input).await.unwrap();

        {
            let mut guard = mgr.inner.write().await;
            guard.instances.get_mut(&prof.id).unwrap().status = InstanceStatus::Active;
        }

        let err = mgr
            .increase_context_and_restart(&prof.id, 16384)
            .await
            .unwrap_err();
        assert_eq!(err.code, ApiErrorCode::RamInsufficient);

        // Active instance and original context_size remain untouched
        let current_prof = mgr
            .list_profiles()
            .await
            .into_iter()
            .find(|p| p.id == prof.id)
            .unwrap();
        assert_eq!(current_prof.context_size, 4096);
        let inst = mgr
            .list_instances()
            .await
            .into_iter()
            .find(|i| i.profile_id == prof.id)
            .unwrap();
        assert_eq!(inst.status, InstanceStatus::Active);
    }

    #[tokio::test]
    async fn autostart_profiles_reattach_silently_and_mark_error_on_missing_files() {
        let gib = 1024 * 1024 * 1024;
        let (dir, mgr, sink) =
            make_custom_manager(Err("no gpu".into()), 32 * gib, vec![], HashMap::new());

        // 1. Live orphan for a start_with_app profile -> silently reattached, NOT in recovery:orphans-found
        let mut auto_ok = sample_input("Julia Auto", ProfileRole::Auxiliary, 11436);
        auto_ok.start_with_app = true;
        let p_auto = mgr.create_profile(auto_ok).await.unwrap();

        // Spawn current test process info? Wait: use a real child process (`cmd /c ping` or `powershell`? No, use current exe or std::process::Command!)
        // Wait: we can't spawn arbitrary scripts, let's spawn `std::process::Command::new(std::env::current_exe().unwrap())`? No, current_exe runs tests!
        // Instead check autostart failure path for missing files + orphan exclusion logic:
        let mut auto_bad = sample_input("Julia Missing", ProfileRole::Auxiliary, 11438);
        auto_bad.start_with_app = true;
        auto_bad.model_path = dir
            .path()
            .join("missing.gguf")
            .to_string_lossy()
            .into_owned();
        let p_bad = mgr.create_profile(auto_bad).await.unwrap();

        // Dead PID in runtime.json should not trigger orphans-found
        let paths = StoragePaths::from_base_dir(dir.path().to_path_buf());
        save_runtime_records(
            &paths,
            &[RuntimeInstanceRecord {
                profile_id: p_auto.id.clone(),
                profile_name: p_auto.name.clone(),
                pid: 999_999,
                process_creation_time: 12345,
                port: p_auto.port,
                started_at_utc: "2026-12-12T00:00:00Z".into(),
            }],
        )
        .unwrap();

        let orphans = mgr.scan_orphans_on_startup().await;
        assert!(orphans.is_empty());
        assert!(sink.orphans.lock().unwrap().is_empty());

        mgr.start_autostart_profiles().await;
        let bad_state = mgr
            .list_instances()
            .await
            .into_iter()
            .find(|i| i.profile_id == p_bad.id)
            .unwrap();
        assert_eq!(bad_state.status, InstanceStatus::Error);
        assert!(bad_state.last_error.is_some());
    }

    #[tokio::test]
    async fn scan_orphans_auto_reattaches_start_with_app_without_emitting_orphans_found() {
        let gib = 1024 * 1024 * 1024;
        let (dir, mgr, sink) =
            make_custom_manager(Err("no gpu".into()), 32 * gib, vec![], HashMap::new());

        let mut auto_input = sample_input("Julia Live", ProfileRole::Auxiliary, 11436);
        auto_input.start_with_app = true;
        let p_auto = mgr.create_profile(auto_input).await.unwrap();

        let mut manual_input = sample_input("Manual Orphan", ProfileRole::Principal, 11440);
        manual_input.start_with_app = false;
        let p_manual = mgr.create_profile(manual_input).await.unwrap();

        let mut child_auto = std::process::Command::new("ping")
            .args(["-n", "10", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let mut child_manual = std::process::Command::new("ping")
            .args(["-n", "10", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();

        let pid_auto = child_auto.id();
        let pid_manual = child_manual.id();
        let ct_auto = crate::infra::process_win::query_process_creation_time(pid_auto).unwrap();
        let ct_manual = crate::infra::process_win::query_process_creation_time(pid_manual).unwrap();

        let paths = StoragePaths::from_base_dir(dir.path().to_path_buf());
        save_runtime_records(
            &paths,
            &[
                RuntimeInstanceRecord {
                    profile_id: p_auto.id.clone(),
                    profile_name: p_auto.name.clone(),
                    pid: pid_auto,
                    process_creation_time: ct_auto,
                    port: p_auto.port,
                    started_at_utc: "2026-12-12T00:00:00Z".into(),
                },
                RuntimeInstanceRecord {
                    profile_id: p_manual.id.clone(),
                    profile_name: p_manual.name.clone(),
                    pid: pid_manual,
                    process_creation_time: ct_manual,
                    port: p_manual.port,
                    started_at_utc: "2026-12-12T00:00:00Z".into(),
                },
            ],
        )
        .unwrap();

        let orphans = mgr.scan_orphans_on_startup().await;
        // Only the manual profile appears in orphans / recovery:orphans-found
        assert_eq!(orphans.len(), 1);
        assert_eq!(orphans[0].profile_id, p_manual.id);
        let emitted_orphans = sink.orphans.lock().unwrap();
        assert_eq!(emitted_orphans.len(), 1);
        assert_eq!(emitted_orphans[0].len(), 1);
        assert_eq!(emitted_orphans[0][0].profile_id, p_manual.id);
        drop(emitted_orphans);

        // The start_with_app profile is silently reattached and Active
        let auto_state = mgr
            .list_instances()
            .await
            .into_iter()
            .find(|i| i.profile_id == p_auto.id)
            .unwrap();
        assert_eq!(auto_state.status, InstanceStatus::Active);
        assert!(auto_state.reattached);
        assert_eq!(auto_state.pid, Some(pid_auto));

        mgr.shutdown_all().await;
        let _ = child_auto.kill();
        let _ = child_manual.kill();
        let _ = child_auto.wait();
        let _ = child_manual.wait();
    }
}
