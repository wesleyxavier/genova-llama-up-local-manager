use llama_server_manager_lib::app::events::{
    EventSink, InstanceState, InstanceStatus, OrphanInstanceInfo, TelemetryUpdatedPayload,
    VramUpdatedPayload,
};
use llama_server_manager_lib::app::instance_manager::{InstanceManager, OrphanAction, RamProvider};
use llama_server_manager_lib::domain::config::{ApiError, ApiErrorCode};
use llama_server_manager_lib::domain::log_classifier::{
    AlertKind, AppAlert, ErrorCategory, ShellLine,
};
use llama_server_manager_lib::domain::profile::{ProcessingMode, ProfileInput, ProfileRole};
use llama_server_manager_lib::domain::vram::{HostSystemStats, VramProvider, VramSnapshot};
use llama_server_manager_lib::infra::health_probe::HttpHealthProbe;
use llama_server_manager_lib::infra::port_probe::{PortOwnerInfo, PortOwnerProbe, TcpPortChecker};
use llama_server_manager_lib::infra::process_win::{
    is_process_alive_with_creation_time, query_process_creation_time, spawn_llama_process,
};
use llama_server_manager_lib::infra::storage::{
    save_runtime_records, RuntimeInstanceRecord, StoragePaths,
};
use std::collections::HashMap;
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::TempDir;

const FAKE_BIN: &str = env!("CARGO_BIN_EXE_fake_llama_server");
const GIB: u64 = 1024 * 1024 * 1024;

struct FixedVramProvider {
    free_bytes: u64,
}

impl VramProvider for FixedVramProvider {
    fn read_vram(&self) -> Result<VramSnapshot, ApiError> {
        Ok(VramSnapshot {
            gpu_name: "NVIDIA GeForce RTX 3060".into(),
            total_bytes: 12 * GIB,
            used_bytes: (12 * GIB).saturating_sub(self.free_bytes),
            free_bytes: self.free_bytes,
            gpu_temperature_c: Some(48),
            driver_version: Some("555.85".into()),
        })
    }
}

struct FixedRamProvider {
    free_bytes: u64,
}

impl RamProvider for FixedRamProvider {
    fn read_host_stats(&self) -> HostSystemStats {
        HostSystemStats {
            sys_ram_used_bytes: 8 * GIB,
            sys_ram_free_bytes: self.free_bytes,
            sys_ram_total_bytes: self.free_bytes + 8 * GIB,
            cpu_logical_cores: 8,
        }
    }
}

#[derive(Default)]
struct MockPortOwnerProbe {
    owners: HashMap<u16, PortOwnerInfo>,
}

impl PortOwnerProbe for MockPortOwnerProbe {
    fn inspect_port_owner(&self, port: u16) -> Option<PortOwnerInfo> {
        self.owners.get(&port).cloned()
    }
}

#[derive(Default)]
struct RecordingSink {
    states: Mutex<Vec<InstanceState>>,
    lines: Mutex<Vec<ShellLine>>,
    alerts: Mutex<Vec<AppAlert>>,
    notifications: Mutex<Vec<(String, String)>>,
    orphans: Mutex<Vec<Vec<OrphanInstanceInfo>>>,
}

impl EventSink for RecordingSink {
    fn emit_instance_state(&self, state: &InstanceState) {
        self.states.lock().unwrap().push(state.clone());
    }
    fn emit_shell_line(&self, line: &ShellLine) {
        self.lines.lock().unwrap().push(line.clone());
    }
    fn emit_alert(&self, alert: &AppAlert) {
        self.alerts.lock().unwrap().push(alert.clone());
    }
    fn emit_vram_updated(&self, _payload: &VramUpdatedPayload) {}
    fn emit_telemetry_updated(&self, _payload: &TelemetryUpdatedPayload) {}
    fn emit_orphans_found(&self, orphans: &[OrphanInstanceInfo]) {
        self.orphans.lock().unwrap().push(orphans.to_vec());
    }
    fn notify_if_window_hidden(&self, title: &str, body: &str) {
        self.notifications
            .lock()
            .unwrap()
            .push((title.to_string(), body.to_string()));
    }
}

fn free_ephemeral_port() -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.local_addr().unwrap().port()
}

fn create_dummy_model(dir: &TempDir, name: &str, size_bytes: u64) -> String {
    let path = dir.path().join(name);
    let f = std::fs::File::create(&path).unwrap();
    f.set_len(size_bytes).unwrap();
    path.to_string_lossy().into_owned()
}

fn base_input(name: &str, role: ProfileRole, model_path: String, port: u16) -> ProfileInput {
    ProfileInput {
        slug: None,
        name: name.into(),
        role,
        start_with_app: false,
        processing_mode: ProcessingMode::Gpu,
        executable_path: Some(FAKE_BIN.into()),
        model_path,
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
        host: "127.0.0.1".into(),
        allow_network_exposure: false,
        port,
        extra_args: vec![],
    }
}

fn make_manager_with_deps(
    dir: &TempDir,
    free_vram_bytes: u64,
    free_ram_bytes: u64,
    port_owners: HashMap<u16, PortOwnerInfo>,
) -> (Arc<InstanceManager>, Arc<RecordingSink>) {
    let paths = StoragePaths::from_base_dir(dir.path().join("appdata"));
    let sink = Arc::new(RecordingSink::default());
    let mgr = InstanceManager::with_dependencies(
        paths,
        Arc::new(FixedVramProvider {
            free_bytes: free_vram_bytes,
        }),
        Arc::new(TcpPortChecker),
        Arc::new(MockPortOwnerProbe {
            owners: port_owners,
        }),
        Arc::new(FixedRamProvider {
            free_bytes: free_ram_bytes,
        }),
        Arc::new(HttpHealthProbe::new()),
        sink.clone(),
        60, // fast backoff in integration tests
    )
    .unwrap();
    (mgr, sink)
}

fn make_manager(dir: &TempDir, free_vram_bytes: u64) -> (Arc<InstanceManager>, Arc<RecordingSink>) {
    make_manager_with_deps(dir, free_vram_bytes, 32 * GIB, HashMap::new())
}

async fn wait_until<F>(timeout: Duration, mut cond: F) -> bool
where
    F: FnMut() -> bool,
{
    let start = std::time::Instant::now();
    while start.elapsed() < timeout {
        if cond() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    false
}

#[tokio::test]
async fn lifecycle_start_health_kv_erase_and_clean_stop_leaves_no_process() {
    let dir = TempDir::new().unwrap();
    let model = create_dummy_model(&dir, "small.gguf", 1024);
    let port = free_ephemeral_port();
    let (mgr, sink) = make_manager(&dir, 11 * GIB);

    let mut input = base_input("IT Normal", ProfileRole::Principal, model, port);
    input.threads = Some(4);
    input.flash_attention = true;
    let prof = mgr.create_profile(input).await.unwrap();

    mgr.start_instance(&prof.id, false).await.unwrap();

    let became_active = wait_until(Duration::from_secs(5), || {
        sink.states
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.profile_id == prof.id && s.status == InstanceStatus::Active)
    })
    .await;
    assert!(became_active, "instance must reach Active via /health");

    let inst = mgr
        .list_instances()
        .await
        .into_iter()
        .find(|i| i.profile_id == prof.id)
        .unwrap();
    let pid = inst.pid.expect("pid must be recorded");
    assert!(inst.activated_at_epoch_ms.is_some());

    let hc = mgr.test_instance_health(&prof.id).await.unwrap();
    assert!(hc.healthy);

    let erased = mgr.erase_slot_kv_cache(&prof.id, Some(0)).await.unwrap();
    assert_eq!(erased.n_erased, 1745);

    mgr.stop_instance(&prof.id).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;

    assert!(!is_process_alive_with_creation_time(pid, 0));
    let stopped = mgr
        .list_instances()
        .await
        .into_iter()
        .find(|i| i.profile_id == prof.id)
        .unwrap();
    assert_eq!(stopped.status, InstanceStatus::Stopped);
}

#[tokio::test]
async fn context_limit_exceeded_streams_to_shell_emits_alert_and_supports_context_bump() {
    let dir = TempDir::new().unwrap();
    let model = create_dummy_model(&dir, "ctx.gguf", 1024);
    let port = free_ephemeral_port();
    let (mgr, sink) = make_manager(&dir, 11 * GIB);

    let mut input = base_input("Ctx Test", ProfileRole::Principal, model, port);
    input.extra_args = vec![
        "--fake-mode".into(),
        "emit_context_error_after_ready".into(),
    ];
    let prof = mgr.create_profile(input).await.unwrap();

    mgr.start_instance(&prof.id, false).await.unwrap();

    let got_alert = wait_until(Duration::from_secs(5), || {
        sink.alerts
            .lock()
            .unwrap()
            .iter()
            .any(|a| a.kind == AlertKind::ContextLimitExceeded && a.profile_id == prof.id)
    })
    .await;
    assert!(got_alert, "must emit ContextLimitExceeded alert");
    assert!(!sink.notifications.lock().unwrap().is_empty());

    let history = mgr.get_shell_history(&prof.id, None).await;
    assert!(history
        .iter()
        .any(|l| l.error_category == Some(ErrorCategory::ContextLimitExceeded)));

    // Remove fake error flag before bumping context & restarting
    mgr.stop_instance(&prof.id).await.unwrap();
    let clean_input = base_input(&prof.name, prof.role, prof.model_path.clone(), port);
    mgr.update_profile(&prof.id, clean_input).await.unwrap();

    mgr.increase_context_and_restart(&prof.id, 16384)
        .await
        .unwrap();
    let active_again = wait_until(Duration::from_secs(5), || {
        sink.states.lock().unwrap().iter().any(|s| {
            s.profile_id == prof.id && s.status == InstanceStatus::Active && s.context_size == 16384
        })
    })
    .await;
    assert!(active_again);
    let updated_prof = mgr
        .list_profiles()
        .await
        .into_iter()
        .find(|p| p.id == prof.id)
        .unwrap();
    assert_eq!(updated_prof.context_size, 16384);

    mgr.shutdown_all().await;
}

#[tokio::test]
async fn auto_restart_recovers_on_transient_crash_and_exhausts_at_5_on_permanent_failure() {
    let dir = TempDir::new().unwrap();
    let model = create_dummy_model(&dir, "crash.gguf", 1024);
    let marker = dir.path().join("crashed_once.flag");
    let port1 = free_ephemeral_port();
    let (mgr, sink) = make_manager(&dir, 11 * GIB);

    // 1. Transient crash: fails first time, succeeds on retry 1 and resets attempt counter to 0
    let mut transient_input = base_input("Transient", ProfileRole::Principal, model.clone(), port1);
    transient_input.extra_args = vec![
        "--fake-mode".into(),
        "crash_once_then_ok".into(),
        "--fake-marker".into(),
        marker.to_string_lossy().into_owned(),
    ];
    let p_transient = mgr.create_profile(transient_input).await.unwrap();

    mgr.start_instance(&p_transient.id, false).await.unwrap();

    let saw_restarting = wait_until(Duration::from_secs(5), || {
        sink.states.lock().unwrap().iter().any(|s| {
            s.profile_id == p_transient.id
                && s.status == InstanceStatus::Restarting
                && s.restart_attempt == 1
        })
    })
    .await;
    assert!(saw_restarting);

    let recovered = wait_until(Duration::from_secs(5), || {
        sink.states.lock().unwrap().iter().any(|s| {
            s.profile_id == p_transient.id
                && s.status == InstanceStatus::Active
                && s.restart_attempt == 0
        })
    })
    .await;
    assert!(recovered, "transient crash must recover to Active");
    mgr.stop_instance(&p_transient.id).await.unwrap();

    // 2. Permanent failure: exhausts 5 retries and emits RestartExhausted alert
    let port2 = free_ephemeral_port();
    let mut perm_input = base_input("AlwaysFail", ProfileRole::Principal, model, port2);
    perm_input.extra_args = vec!["--fake-mode".into(), "always_fail".into()];
    let p_perm = mgr.create_profile(perm_input).await.unwrap();

    mgr.start_instance(&p_perm.id, false).await.unwrap();
    let exhausted = wait_until(Duration::from_secs(8), || {
        sink.alerts
            .lock()
            .unwrap()
            .iter()
            .any(|a| a.kind == AlertKind::RestartExhausted && a.profile_id == p_perm.id)
    })
    .await;
    assert!(
        exhausted,
        "must exhaust 5 attempts and emit RestartExhausted"
    );

    let inst = mgr
        .list_instances()
        .await
        .into_iter()
        .find(|i| i.profile_id == p_perm.id)
        .unwrap();
    assert_eq!(inst.status, InstanceStatus::Error);
    assert_eq!(inst.restart_attempt, 5);

    let cleared = mgr.clear_instance_error(&p_perm.id, false).await.unwrap();
    assert_eq!(cleared.status, InstanceStatus::Stopped);
}

#[tokio::test]
async fn multi_instance_blocks_duplicate_config_port_and_allows_cpu() {
    let dir = TempDir::new().unwrap();
    let model = create_dummy_model(&dir, "m.gguf", 1024);
    let port_a = free_ephemeral_port();
    let port_b = free_ephemeral_port();
    let port_c = free_ephemeral_port();
    let (mgr, sink) = make_manager(&dir, 3 * GIB);

    let p_a = mgr
        .create_profile(base_input(
            "Model A",
            ProfileRole::Auxiliary,
            model.clone(),
            port_a,
        ))
        .await
        .unwrap();

    mgr.start_instance(&p_a.id, false).await.unwrap();
    assert!(
        wait_until(Duration::from_secs(5), || {
            sink.states
                .lock()
                .unwrap()
                .iter()
                .any(|s| s.profile_id == p_a.id && s.status == InstanceStatus::Active)
        })
        .await
    );

    // Duplicate config on different port must be blocked
    let p_dup = mgr
        .duplicate_profile(&p_a.id, "Model A Clone".into(), port_b)
        .await
        .unwrap();
    let dup_err = mgr.start_instance(&p_dup.id, false).await.unwrap_err();
    assert_eq!(dup_err.code, ApiErrorCode::DuplicateActiveConfig);

    // Same port on different config must be blocked
    let mut clash_input = base_input("Port Clash", ProfileRole::Auxiliary, model.clone(), port_a);
    clash_input.processing_mode = ProcessingMode::CpuOnly;
    clash_input.context_size = 8192;
    let p_port_clash = mgr.create_profile(clash_input).await.unwrap();
    let port_err = mgr
        .start_instance(&p_port_clash.id, false)
        .await
        .unwrap_err();
    assert_eq!(port_err.code, ApiErrorCode::PortInUse);

    // CpuOnly Principal on free port succeeds simultaneously alongside Auxiliary GPU instance
    let mut cpu_input = base_input("CPU Only", ProfileRole::Principal, model, port_c);
    cpu_input.processing_mode = ProcessingMode::CpuOnly;
    cpu_input.threads = Some(4);
    let p_cpu = mgr.create_profile(cpu_input).await.unwrap();
    mgr.start_instance(&p_cpu.id, false).await.unwrap();
    assert!(
        wait_until(Duration::from_secs(5), || {
            sink.states
                .lock()
                .unwrap()
                .iter()
                .any(|s| s.profile_id == p_cpu.id && s.status == InstanceStatus::Active)
        })
        .await
    );

    mgr.shutdown_all().await;
}

#[tokio::test]
async fn principal_exclusivity_blocks_without_force_and_replaces_when_forced() {
    let dir = TempDir::new().unwrap();
    let model = create_dummy_model(&dir, "principal.gguf", 1024);
    let port_p1 = free_ephemeral_port();
    let port_p2 = free_ephemeral_port();
    let port_aux = free_ephemeral_port();
    let (mgr, sink) = make_manager(&dir, 11 * GIB);

    let p1 = mgr
        .create_profile(base_input(
            "Principal 1",
            ProfileRole::Principal,
            model.clone(),
            port_p1,
        ))
        .await
        .unwrap();
    let p2 = mgr
        .create_profile(base_input(
            "Principal 2",
            ProfileRole::Principal,
            model.clone(),
            port_p2,
        ))
        .await
        .unwrap();
    let mut aux_input = base_input("Auxiliar", ProfileRole::Auxiliary, model, port_aux);
    aux_input.processing_mode = ProcessingMode::CpuOnly;
    let p_aux = mgr.create_profile(aux_input).await.unwrap();

    mgr.start_instance(&p1.id, false).await.unwrap();
    mgr.start_instance(&p_aux.id, false).await.unwrap();
    assert!(
        wait_until(Duration::from_secs(5), || {
            let states = sink.states.lock().unwrap();
            states
                .iter()
                .any(|s| s.profile_id == p1.id && s.status == InstanceStatus::Active)
                && states
                    .iter()
                    .any(|s| s.profile_id == p_aux.id && s.status == InstanceStatus::Active)
        })
        .await
    );

    let p1_pid = mgr
        .list_instances()
        .await
        .into_iter()
        .find(|i| i.profile_id == p1.id)
        .unwrap()
        .pid
        .expect("p1 must have pid");

    // Without force, starting p2 fails with PrincipalAlreadyActive
    let err = mgr.start_instance(&p2.id, false).await.unwrap_err();
    assert_eq!(err.code, ApiErrorCode::PrincipalAlreadyActive);
    let details = err.details.expect("must return active principal details");
    assert_eq!(
        details.get("active_profile_id").and_then(|v| v.as_str()),
        Some(p1.id.as_str())
    );
    assert_eq!(
        details.get("port").and_then(|v| v.as_u64()),
        Some(u64::from(port_p1))
    );

    // With force_replace_principal = true, p1 stops and p2 starts while Auxiliary stays Active
    mgr.start_instance(&p2.id, true).await.unwrap();
    assert!(
        wait_until(Duration::from_secs(5), || {
            sink.states
                .lock()
                .unwrap()
                .iter()
                .any(|s| s.profile_id == p2.id && s.status == InstanceStatus::Active)
        })
        .await
    );

    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!is_process_alive_with_creation_time(p1_pid, 0));

    let instances = mgr.list_instances().await;
    let p1_state = instances.iter().find(|i| i.profile_id == p1.id).unwrap();
    let p2_state = instances.iter().find(|i| i.profile_id == p2.id).unwrap();
    let aux_state = instances.iter().find(|i| i.profile_id == p_aux.id).unwrap();
    assert_eq!(p1_state.status, InstanceStatus::Stopped);
    assert_eq!(p2_state.status, InstanceStatus::Active);
    assert_eq!(aux_state.status, InstanceStatus::Active);

    mgr.shutdown_all().await;
}

#[tokio::test]
async fn vram_low_emits_vram_blocked_alert_without_blocking_gpu_start() {
    let dir = TempDir::new().unwrap();
    let model = create_dummy_model(&dir, "vram_warn.gguf", 512 * 1024 * 1024);
    let port = free_ephemeral_port();
    // 1 GiB free VRAM is below the 2 GiB - 500 MiB effective reserve -> VramLowWarning
    let (mgr, sink) = make_manager(&dir, GIB);

    let prof = mgr
        .create_profile(base_input("GPU Warn", ProfileRole::Principal, model, port))
        .await
        .unwrap();

    let started = mgr.start_instance(&prof.id, false).await.unwrap();
    assert!(
        started.memory_warning.is_some(),
        "low VRAM must attach non-blocking memory_warning"
    );

    let became_active = wait_until(Duration::from_secs(5), || {
        sink.states
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.profile_id == prof.id && s.status == InstanceStatus::Active)
    })
    .await;
    assert!(became_active, "low VRAM must NOT block GPU startup");

    assert!(
        sink.alerts
            .lock()
            .unwrap()
            .iter()
            .any(|a| a.kind == AlertKind::VramBlocked && a.profile_id == prof.id),
        "must emit VramBlocked alert"
    );
    assert!(mgr
        .list_alerts()
        .await
        .iter()
        .any(|a| a.kind == AlertKind::VramBlocked && a.profile_id == prof.id));

    mgr.shutdown_all().await;
}

#[tokio::test]
async fn external_port_owner_blocks_with_port_in_use_external_and_updates_state() {
    let dir = TempDir::new().unwrap();
    let model = create_dummy_model(&dir, "ext_port.gguf", 1024);

    // Hold a real socket open so TcpPortChecker detects port in use
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let occupied_port = listener.local_addr().unwrap().port();

    let mut owners = HashMap::new();
    owners.insert(
        occupied_port,
        PortOwnerInfo {
            port: occupied_port,
            pid: 42424,
            process_name: "external-llama.exe".into(),
            is_managed: false,
        },
    );
    let (mgr, sink) = make_manager_with_deps(&dir, 11 * GIB, 32 * GIB, owners);

    let prof = mgr
        .create_profile(base_input(
            "Ext Port",
            ProfileRole::Principal,
            model,
            occupied_port,
        ))
        .await
        .unwrap();

    let err = mgr.start_instance(&prof.id, false).await.unwrap_err();
    assert_eq!(err.code, ApiErrorCode::PortInUseExternal);
    let details = err.details.expect("PortInUseExternal must carry details");
    assert_eq!(
        details.get("port").and_then(|v| v.as_u64()),
        Some(u64::from(occupied_port))
    );
    assert_eq!(details.get("pid").and_then(|v| v.as_u64()), Some(42424));
    assert_eq!(
        details.get("process_name").and_then(|v| v.as_str()),
        Some("external-llama.exe")
    );

    let inst = mgr
        .list_instances()
        .await
        .into_iter()
        .find(|i| i.profile_id == prof.id)
        .unwrap();
    assert_eq!(inst.status, InstanceStatus::Stopped);
    let owner = inst
        .external_port_owner
        .expect("external_port_owner must be stored on state");
    assert_eq!(owner.pid, 42424);
    assert_eq!(owner.process_name, "external-llama.exe");
    assert!(!owner.is_managed);
    assert!(sink.states.lock().unwrap().iter().any(|s| {
        s.profile_id == prof.id
            && s.external_port_owner
                .as_ref()
                .is_some_and(|o| o.pid == 42424)
    }));

    drop(listener);
}

#[tokio::test]
async fn ram_insufficient_blocks_cpu_start_with_details() {
    let dir = TempDir::new().unwrap();
    let model = create_dummy_model(&dir, "heavy_cpu.gguf", 2 * GIB);
    let port = free_ephemeral_port();
    let (mgr, _sink) = make_manager_with_deps(&dir, 11 * GIB, 128 * 1024 * 1024, HashMap::new());

    let mut input = base_input("Heavy CPU", ProfileRole::Principal, model, port);
    input.processing_mode = ProcessingMode::CpuOnly;
    let prof = mgr.create_profile(input).await.unwrap();

    let err = mgr.start_instance(&prof.id, false).await.unwrap_err();
    assert_eq!(err.code, ApiErrorCode::RamInsufficient);
    assert!(
        err.details.is_some(),
        "RamInsufficient must include structured memory details"
    );

    let inst = mgr
        .list_instances()
        .await
        .into_iter()
        .find(|i| i.profile_id == prof.id)
        .unwrap();
    assert_eq!(inst.status, InstanceStatus::Stopped);
}

#[tokio::test]
async fn increase_context_and_restart_restarts_process_with_updated_context() {
    let dir = TempDir::new().unwrap();
    let model = create_dummy_model(&dir, "ctx_restart.gguf", 1024);
    let port = free_ephemeral_port();
    let (mgr, sink) = make_manager(&dir, 11 * GIB);

    let prof = mgr
        .create_profile(base_input(
            "Ctx Restart",
            ProfileRole::Principal,
            model,
            port,
        ))
        .await
        .unwrap();

    mgr.start_instance(&prof.id, false).await.unwrap();
    assert!(
        wait_until(Duration::from_secs(5), || {
            sink.states.lock().unwrap().iter().any(|s| {
                s.profile_id == prof.id
                    && s.status == InstanceStatus::Active
                    && s.context_size == 4096
            })
        })
        .await
    );

    let old_pid = mgr
        .list_instances()
        .await
        .into_iter()
        .find(|i| i.profile_id == prof.id)
        .unwrap()
        .pid
        .expect("initial instance must have pid");

    let restarted = mgr
        .increase_context_and_restart(&prof.id, 16384)
        .await
        .unwrap();
    assert_eq!(restarted.context_size, 16384);

    assert!(
        wait_until(Duration::from_secs(5), || {
            sink.states.lock().unwrap().iter().any(|s| {
                s.profile_id == prof.id
                    && s.status == InstanceStatus::Active
                    && s.context_size == 16384
            })
        })
        .await
    );

    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!is_process_alive_with_creation_time(old_pid, 0));

    let current_inst = mgr
        .list_instances()
        .await
        .into_iter()
        .find(|i| i.profile_id == prof.id)
        .unwrap();
    assert_eq!(current_inst.status, InstanceStatus::Active);
    assert_eq!(current_inst.context_size, 16384);
    let new_pid = current_inst.pid.expect("restarted instance must have pid");
    assert_ne!(new_pid, old_pid);

    let updated_prof = mgr
        .list_profiles()
        .await
        .into_iter()
        .find(|p| p.id == prof.id)
        .unwrap();
    assert_eq!(updated_prof.context_size, 16384);

    let history = mgr.get_shell_history(&prof.id, None).await;
    assert!(
        history.iter().any(|l| l.text.contains("n_ctx=16384")),
        "restarted fake_llama_server must receive -c 16384"
    );

    mgr.shutdown_all().await;
}

#[tokio::test]
async fn startup_orphan_recovery_detects_and_terminates_surviving_process() {
    let dir = TempDir::new().unwrap();
    let port = free_ephemeral_port();
    let spawned = spawn_llama_process(
        FAKE_BIN,
        &[
            "--host".into(),
            "127.0.0.1".into(),
            "--port".into(),
            port.to_string(),
        ],
    )
    .unwrap();
    let pid = spawned.pid;
    let creation = query_process_creation_time(pid).unwrap();
    // Drop spawned.job WITHOUT terminate_tree -> simulates manager abrupt crash
    drop(spawned.job);
    drop(spawned.child);

    let (mgr, _sink) = make_manager(&dir, 11 * GIB);
    let paths = StoragePaths::from_base_dir(dir.path().join("appdata"));
    save_runtime_records(
        &paths,
        &[RuntimeInstanceRecord {
            profile_id: "default".into(),
            profile_name: "Perfil Padrão".into(),
            pid,
            process_creation_time: creation,
            port,
            started_at_utc: "2026-11-18T15:00:00Z".into(),
        }],
    )
    .unwrap();

    tokio::time::sleep(Duration::from_millis(120)).await;
    let orphans = mgr.scan_orphans_on_startup().await;
    assert_eq!(orphans.len(), 1);
    assert_eq!(orphans[0].pid, pid);

    mgr.resolve_orphan_instance("default", OrphanAction::Terminate)
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!is_process_alive_with_creation_time(pid, creation));
}
