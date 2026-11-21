use llama_server_manager_lib::app::events::{
    EventSink, InstanceState, InstanceStatus, OrphanInstanceInfo, TelemetryUpdatedPayload,
    VramUpdatedPayload,
};
use llama_server_manager_lib::app::instance_manager::{InstanceManager, OrphanAction};
use llama_server_manager_lib::domain::config::{ApiError, ApiErrorCode};
use llama_server_manager_lib::domain::log_classifier::{
    AlertKind, AppAlert, ErrorCategory, ShellLine,
};
use llama_server_manager_lib::domain::profile::{ProcessingMode, ProfileInput};
use llama_server_manager_lib::domain::vram::{VramProvider, VramSnapshot};
use llama_server_manager_lib::infra::health_probe::HttpHealthProbe;
use llama_server_manager_lib::infra::port_probe::TcpPortChecker;
use llama_server_manager_lib::infra::process_win::{
    is_process_alive_with_creation_time, query_process_creation_time, spawn_llama_process,
};
use llama_server_manager_lib::infra::storage::{
    save_runtime_records, RuntimeInstanceRecord, StoragePaths,
};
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

fn create_dummy_model(dir: &TempDir, name: &str, size_bytes: usize) -> String {
    let path = dir.path().join(name);
    let f = std::fs::File::create(&path).unwrap();
    f.set_len(size_bytes as u64).unwrap();
    path.to_string_lossy().into_owned()
}

fn make_manager(dir: &TempDir, free_vram_bytes: u64) -> (Arc<InstanceManager>, Arc<RecordingSink>) {
    let paths = StoragePaths::from_base_dir(dir.path().join("appdata"));
    let sink = Arc::new(RecordingSink::default());
    let mgr = InstanceManager::with_backoff_base_ms(
        paths,
        Arc::new(FixedVramProvider {
            free_bytes: free_vram_bytes,
        }),
        Arc::new(TcpPortChecker),
        Arc::new(HttpHealthProbe::new()),
        sink.clone(),
        60, // fast backoff in integration tests
    )
    .unwrap();
    (mgr, sink)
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

    let prof = mgr
        .create_profile(ProfileInput {
            name: "IT Normal".into(),
            processing_mode: ProcessingMode::Gpu,
            executable_path: FAKE_BIN.into(),
            model_path: model,
            context_size: 4096,
            threads: Some(4),
            flash_attention: true,
            host: "127.0.0.1".into(),
            allow_network_exposure: false,
            port,
            extra_args: vec![],
        })
        .await
        .unwrap();

    mgr.start_instance(&prof.id).await.unwrap();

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

    let prof = mgr
        .create_profile(ProfileInput {
            name: "Ctx Test".into(),
            processing_mode: ProcessingMode::Gpu,
            executable_path: FAKE_BIN.into(),
            model_path: model,
            context_size: 4096,
            threads: None,
            flash_attention: false,
            host: "127.0.0.1".into(),
            allow_network_exposure: false,
            port,
            extra_args: vec![
                "--fake-mode".into(),
                "emit_context_error_after_ready".into(),
            ],
        })
        .await
        .unwrap();

    mgr.start_instance(&prof.id).await.unwrap();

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
    let mut clean_input = ProfileInput {
        name: prof.name.clone(),
        processing_mode: prof.processing_mode,
        executable_path: prof.executable_path.clone(),
        model_path: prof.model_path.clone(),
        context_size: 4096,
        threads: None,
        flash_attention: false,
        host: prof.host.clone(),
        allow_network_exposure: false,
        port,
        extra_args: vec![],
    };
    clean_input.context_size = 4096;
    mgr.update_profile(&prof.id, clean_input).await.unwrap();

    mgr.increase_context_and_restart(&prof.id, 16384)
        .await
        .unwrap();
    let active_again = wait_until(Duration::from_secs(5), || {
        sink.states
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.profile_id == prof.id && s.status == InstanceStatus::Active)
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
    let p_transient = mgr
        .create_profile(ProfileInput {
            name: "Transient".into(),
            processing_mode: ProcessingMode::Gpu,
            executable_path: FAKE_BIN.into(),
            model_path: model.clone(),
            context_size: 4096,
            threads: None,
            flash_attention: false,
            host: "127.0.0.1".into(),
            allow_network_exposure: false,
            port: port1,
            extra_args: vec![
                "--fake-mode".into(),
                "crash_once_then_ok".into(),
                "--fake-marker".into(),
                marker.to_string_lossy().into_owned(),
            ],
        })
        .await
        .unwrap();

    mgr.start_instance(&p_transient.id).await.unwrap();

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
    let p_perm = mgr
        .create_profile(ProfileInput {
            name: "AlwaysFail".into(),
            processing_mode: ProcessingMode::Gpu,
            executable_path: FAKE_BIN.into(),
            model_path: model,
            context_size: 4096,
            threads: None,
            flash_attention: false,
            host: "127.0.0.1".into(),
            allow_network_exposure: false,
            port: port2,
            extra_args: vec!["--fake-mode".into(), "always_fail".into()],
        })
        .await
        .unwrap();

    mgr.start_instance(&p_perm.id).await.unwrap();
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
async fn multi_instance_blocks_duplicate_config_port_and_insufficient_vram_but_allows_cpu() {
    let dir = TempDir::new().unwrap();
    let model = create_dummy_model(&dir, "m.gguf", 1024);
    let port_a = free_ephemeral_port();
    let port_b = free_ephemeral_port();
    let port_c = free_ephemeral_port();
    let (mgr, sink) = make_manager(&dir, 3 * GIB); // 3 GiB free -> small 1KB GPU model allowed

    let p_a = mgr
        .create_profile(ProfileInput {
            name: "Model A".into(),
            processing_mode: ProcessingMode::Gpu,
            executable_path: FAKE_BIN.into(),
            model_path: model.clone(),
            context_size: 4096,
            threads: None,
            flash_attention: false,
            host: "127.0.0.1".into(),
            allow_network_exposure: false,
            port: port_a,
            extra_args: vec![],
        })
        .await
        .unwrap();

    mgr.start_instance(&p_a.id).await.unwrap();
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

    // Duplicate config on different port must be blocked (FR-010)
    let p_dup = mgr
        .duplicate_profile(&p_a.id, "Model A Clone".into(), port_b)
        .await
        .unwrap();
    let dup_err = mgr.start_instance(&p_dup.id).await.unwrap_err();
    assert_eq!(dup_err.code, ApiErrorCode::DuplicateActiveConfig);

    // Same port on different config must be blocked (FR-011)
    let p_port_clash = mgr
        .create_profile(ProfileInput {
            name: "Port Clash".into(),
            processing_mode: ProcessingMode::CpuOnly,
            executable_path: FAKE_BIN.into(),
            model_path: model.clone(),
            context_size: 8192,
            threads: None,
            flash_attention: false,
            host: "127.0.0.1".into(),
            allow_network_exposure: false,
            port: port_a,
            extra_args: vec![],
        })
        .await
        .unwrap();
    let port_err = mgr.start_instance(&p_port_clash.id).await.unwrap_err();
    assert_eq!(port_err.code, ApiErrorCode::PortInUse);

    // CpuOnly profile on free port succeeds simultaneously alongside GPU instance (FR-012a)
    let p_cpu = mgr
        .create_profile(ProfileInput {
            name: "CPU Only".into(),
            processing_mode: ProcessingMode::CpuOnly,
            executable_path: FAKE_BIN.into(),
            model_path: model,
            context_size: 4096,
            threads: Some(4),
            flash_attention: false,
            host: "127.0.0.1".into(),
            allow_network_exposure: false,
            port: port_c,
            extra_args: vec![],
        })
        .await
        .unwrap();
    mgr.start_instance(&p_cpu.id).await.unwrap();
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
