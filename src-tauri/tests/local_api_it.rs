use llama_server_manager_lib::app::events::{
    EventSink, InstanceState, InstanceStatus, OrphanInstanceInfo, TelemetryUpdatedPayload,
    VramUpdatedPayload,
};
use llama_server_manager_lib::app::instance_manager::InstanceManager;
use llama_server_manager_lib::app::local_api::LocalApiServer;
use llama_server_manager_lib::domain::config::{ApiError, ApiErrorCode};
use llama_server_manager_lib::domain::log_classifier::{AppAlert, ShellLine};
use llama_server_manager_lib::domain::profile::{
    KvCacheType, ProcessingMode, ProfileInput, ProfileRole,
};
use llama_server_manager_lib::domain::vram::{VramProvider, VramSnapshot};
use llama_server_manager_lib::infra::health_probe::HttpHealthProbe;
use llama_server_manager_lib::infra::port_probe::TcpPortChecker;
use llama_server_manager_lib::infra::storage::StoragePaths;
use reqwest::StatusCode;
use serde_json::Value;
use std::net::{IpAddr, Ipv4Addr, TcpListener};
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
}

impl EventSink for RecordingSink {
    fn emit_instance_state(&self, state: &InstanceState) {
        self.states.lock().unwrap().push(state.clone());
    }
    fn emit_shell_line(&self, _line: &ShellLine) {}
    fn emit_alert(&self, _alert: &AppAlert) {}
    fn emit_vram_updated(&self, _payload: &VramUpdatedPayload) {}
    fn emit_telemetry_updated(&self, _payload: &TelemetryUpdatedPayload) {}
    fn emit_orphans_found(&self, _orphans: &[OrphanInstanceInfo]) {}
    fn notify_if_window_hidden(&self, _title: &str, _body: &str) {}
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

fn make_manager(dir: &TempDir) -> Arc<InstanceManager> {
    let paths = StoragePaths::from_base_dir(dir.path().join("appdata"));
    let sink = Arc::new(RecordingSink::default());
    InstanceManager::with_backoff_base_ms(
        paths,
        Arc::new(FixedVramProvider {
            free_bytes: 10 * GIB,
        }),
        Arc::new(TcpPortChecker),
        Arc::new(HttpHealthProbe::new()),
        sink,
        60,
    )
    .unwrap()
}

fn sample_input(
    name: &str,
    slug: Option<&str>,
    role: ProfileRole,
    model_path: String,
    port: u16,
) -> ProfileInput {
    ProfileInput {
        slug: slug.map(str::to_string),
        name: name.to_string(),
        role,
        start_with_app: false,
        processing_mode: ProcessingMode::Gpu,
        executable_path: Some(FAKE_BIN.to_string()),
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
        parallel: Some(1),
        fit: None,
        flash_attention: true,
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
        extra_args: vec![],
    }
}

async fn wait_until<F, Fut>(timeout: Duration, mut cond: F) -> bool
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    let start = std::time::Instant::now();
    while start.elapsed() < timeout {
        if cond().await {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    false
}

#[tokio::test]
async fn local_api_binds_only_to_loopback_and_supports_clean_shutdown_and_reload() {
    let dir = TempDir::new().unwrap();
    let mgr = make_manager(&dir);
    let server = LocalApiServer::new(Arc::clone(&mgr));

    let addr = server.start(0).await.unwrap();
    assert_eq!(addr.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert!(server.is_running().await);
    assert_eq!(server.bound_addr().await, Some(addr));

    let client = reqwest::Client::new();
    let resp = client
        .get(format!("http://{addr}/status"))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("application/json; charset=utf-8")
    );

    // Reload to a new port
    let next_port = free_ephemeral_port();
    let new_addr = server.reload(true, next_port).await.unwrap().unwrap();
    assert_eq!(new_addr.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert_eq!(new_addr.port(), next_port);

    // Old port is no longer listening
    let old_err = client.get(format!("http://{addr}/status")).send().await;
    assert!(
        old_err.is_err(),
        "old port should refuse connections after reload"
    );

    // New port responds
    let resp2 = client
        .get(format!("http://{new_addr}/status"))
        .send()
        .await
        .unwrap();
    assert_eq!(resp2.status(), StatusCode::OK);

    // Reload onto an occupied port returns LocalApiBindFailed and keeps running cleanly
    let blocker = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let blocked_port = blocker.local_addr().unwrap().port();
    let bind_err = server.reload(true, blocked_port).await.unwrap_err();
    assert_eq!(bind_err.code, ApiErrorCode::LocalApiBindFailed);
    drop(blocker);

    // Clean shutdown via reload(false, ...)
    assert_eq!(server.reload(false, next_port).await.unwrap(), None);
    assert!(!server.is_running().await);
    assert_eq!(server.bound_addr().await, None);
    let closed_err = client.get(format!("http://{new_addr}/status")).send().await;
    assert!(closed_err.is_err(), "port must be closed after shutdown");
}

#[tokio::test]
async fn local_api_slug_resolution_status_and_stop_idempotency() {
    let dir = TempDir::new().unwrap();
    let mgr = make_manager(&dir);

    let m_julia = create_dummy_model(&dir, "julia.gguf", 4096);
    let m_gemma4 = create_dummy_model(&dir, "gemma4.gguf", 4096);
    let m_gemma2 = create_dummy_model(&dir, "gemma2.gguf", 4096);

    let julia = mgr
        .create_profile(sample_input(
            "Julia-1 BF16",
            Some("julia-1-bf16"),
            ProfileRole::Auxiliary,
            m_julia,
            free_ephemeral_port(),
        ))
        .await
        .unwrap();
    let gemma4 = mgr
        .create_profile(sample_input(
            "Gemma 4 MTP",
            Some("gemma-4-mtp"),
            ProfileRole::Principal,
            m_gemma4,
            free_ephemeral_port(),
        ))
        .await
        .unwrap();
    let _gemma2 = mgr
        .create_profile(sample_input(
            "Gemma 2 9B",
            Some("gemma-2-9b"),
            ProfileRole::Principal,
            m_gemma2,
            free_ephemeral_port(),
        ))
        .await
        .unwrap();

    let server = LocalApiServer::new(Arc::clone(&mgr));
    let addr = server.start(0).await.unwrap();
    let client = reqwest::Client::new();

    // Initial GET /status
    let status_body: Value = client
        .get(format!("http://{addr}/status"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(status_body["principal"], "parado");
    assert!(status_body["active_principal"].is_null());
    assert!(status_body["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["slug"] == "julia-1-bf16"
            && p["status"] == "stopped"
            && p["status_pt"] == "parado"));

    // GET /status/principal when no Principal is active
    let principal_idle: Value = client
        .get(format!("http://{addr}/status/principal"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(principal_idle["principal"], "parado");
    assert!(principal_idle["profile"].is_null());

    // Special alias "principal" is NOT valid for POST /start or POST /stop
    let start_principal_alias = client
        .post(format!("http://{addr}/start/principal"))
        .send()
        .await
        .unwrap();
    assert_eq!(start_principal_alias.status(), StatusCode::NOT_FOUND);
    let stop_principal_alias = client
        .post(format!("http://{addr}/stop/principal"))
        .send()
        .await
        .unwrap();
    assert_eq!(stop_principal_alias.status(), StatusCode::NOT_FOUND);

    // Start Julia by unique prefix "julia"
    let start_resp = client
        .post(format!("http://{addr}/start/julia"))
        .send()
        .await
        .unwrap();
    assert_eq!(start_resp.status(), StatusCode::OK);
    let start_json: Value = start_resp.json().await.unwrap();
    assert_eq!(start_json["ok"], true);
    assert_eq!(start_json["started_profile"]["id"], julia.id);
    assert_eq!(start_json["started_profile"]["slug"], "julia-1-bf16");
    assert!(start_json["stopped_profile"].is_null());

    let became_active = wait_until(Duration::from_secs(5), || async {
        mgr.list_instances()
            .await
            .into_iter()
            .any(|i| i.profile_id == julia.id && i.status == InstanceStatus::Active)
    })
    .await;
    assert!(became_active, "julia should reach Active");

    // Case-insensitive exact slug match
    let by_slug_ci: Value = client
        .get(format!("http://{addr}/status/JULIA-1-BF16"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(by_slug_ci["JULIA-1-BF16"], "ativo");
    assert_eq!(by_slug_ci["principal"], "parado");
    assert_eq!(by_slug_ci["profile"]["id"], julia.id);
    assert_eq!(by_slug_ci["profile"]["status"], "active");
    assert!(by_slug_ci["profile"]["pid"].as_u64().is_some());

    // Exact ID match
    let by_id: Value = client
        .get(format!("http://{addr}/status/{}", julia.id))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(by_id[&julia.id], "ativo");
    assert_eq!(by_id["profile"]["slug"], "julia-1-bf16");

    // Unique prefix match
    let by_prefix: Value = client
        .get(format!("http://{addr}/status/julia"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(by_prefix["julia"], "ativo");

    // Ambiguous prefix "gemma" -> 409 Conflict (AMBIGUOUS_SLUG)
    let amb_resp = client
        .get(format!("http://{addr}/status/gemma"))
        .send()
        .await
        .unwrap();
    assert_eq!(amb_resp.status(), StatusCode::CONFLICT);
    let amb_json: Value = amb_resp.json().await.unwrap();
    assert_eq!(amb_json["code"], "AMBIGUOUS_SLUG");

    // Exact slug still resolves even when sharing prefix
    let exact_gemma4 = client
        .get(format!("http://{addr}/status/gemma-4-mtp"))
        .send()
        .await
        .unwrap();
    assert_eq!(exact_gemma4.status(), StatusCode::OK);
    let exact_gemma4_json: Value = exact_gemma4.json().await.unwrap();
    assert_eq!(exact_gemma4_json["profile"]["id"], gemma4.id);

    // Stop active Julia -> already_stopped = false
    let stop1 = client
        .post(format!("http://{addr}/stop/julia"))
        .send()
        .await
        .unwrap();
    assert_eq!(stop1.status(), StatusCode::OK);
    let stop1_json: Value = stop1.json().await.unwrap();
    assert_eq!(stop1_json["ok"], true);
    assert_eq!(stop1_json["profile"]["id"], julia.id);
    assert_eq!(stop1_json["profile"]["status"], "stopped");
    assert_eq!(stop1_json["already_stopped"], false);

    // Stop already-stopped Julia -> idempotent, already_stopped = true
    let stop2 = client
        .post(format!("http://{addr}/stop/julia-1-bf16"))
        .send()
        .await
        .unwrap();
    assert_eq!(stop2.status(), StatusCode::OK);
    let stop2_json: Value = stop2.json().await.unwrap();
    assert_eq!(stop2_json["ok"], true);
    assert_eq!(stop2_json["profile"]["status"], "stopped");
    assert_eq!(stop2_json["already_stopped"], true);

    server.stop().await;
    mgr.shutdown_all().await;
}

#[tokio::test]
async fn local_api_direct_principal_switch_and_preserves_active_on_error() {
    let dir = TempDir::new().unwrap();
    let mgr = make_manager(&dir);

    let m_qwen = create_dummy_model(&dir, "qwen.gguf", 4096);
    let m_gemma = create_dummy_model(&dir, "gemma.gguf", 4096);
    let m_broken = dir.path().join("does-not-exist.gguf");
    let shared_port = free_ephemeral_port();

    let qwen = mgr
        .create_profile(sample_input(
            "Qwen 3.6 35B híbrido",
            Some("qwen-3-6-35b-hibrido"),
            ProfileRole::Principal,
            m_qwen,
            shared_port,
        ))
        .await
        .unwrap();
    let gemma = mgr
        .create_profile(sample_input(
            "Gemma 4 + MTP + visão",
            Some("gemma-4-mtp"),
            ProfileRole::Principal,
            m_gemma,
            shared_port,
        ))
        .await
        .unwrap();
    let _broken = mgr
        .create_profile(sample_input(
            "Broken Principal",
            Some("broken-principal"),
            ProfileRole::Principal,
            m_broken.to_string_lossy().into_owned(),
            shared_port,
        ))
        .await
        .unwrap();

    let server = LocalApiServer::new(Arc::clone(&mgr));
    let addr = server.start(0).await.unwrap();
    let client = reqwest::Client::new();

    // Start first Principal (qwen)
    let r1 = client
        .post(format!("http://{addr}/start/qwen"))
        .send()
        .await
        .unwrap();
    assert_eq!(r1.status(), StatusCode::OK);
    let j1: Value = r1.json().await.unwrap();
    assert_eq!(j1["started_profile"]["id"], qwen.id);
    assert!(j1["stopped_profile"].is_null());

    let qwen_active = wait_until(Duration::from_secs(5), || async {
        mgr.list_instances()
            .await
            .into_iter()
            .any(|i| i.profile_id == qwen.id && i.status == InstanceStatus::Active)
    })
    .await;
    assert!(qwen_active, "qwen should become Active");

    // GET /status/principal now reflects active qwen
    let p_status: Value = client
        .get(format!("http://{addr}/status/principal"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(p_status["principal"], "ativo");
    assert_eq!(p_status["profile"]["id"], qwen.id);

    // Attempt switch to broken-principal -> fails 422 BEFORE stopping qwen
    let bad_switch = client
        .post(format!("http://{addr}/start/broken-principal"))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_switch.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let bad_json: Value = bad_switch.json().await.unwrap();
    assert_eq!(bad_json["code"], "FILE_NOT_FOUND");

    let qwen_still_active = mgr
        .list_instances()
        .await
        .into_iter()
        .any(|i| i.profile_id == qwen.id && i.status == InstanceStatus::Active);
    assert!(
        qwen_still_active,
        "active Principal must NOT be stopped if target fails validation"
    );

    // Direct switch to valid Principal gemma on the SAME port
    let switch_resp = client
        .post(format!("http://{addr}/start/gemma"))
        .send()
        .await
        .unwrap();
    assert_eq!(switch_resp.status(), StatusCode::OK);
    let switch_json: Value = switch_resp.json().await.unwrap();
    assert_eq!(switch_json["ok"], true);
    assert_eq!(switch_json["started_profile"]["id"], gemma.id);
    assert_eq!(switch_json["started_profile"]["slug"], "gemma-4-mtp");
    assert_eq!(switch_json["started_profile"]["port"], shared_port);
    assert_eq!(switch_json["stopped_profile"]["id"], qwen.id);
    assert_eq!(
        switch_json["stopped_profile"]["slug"],
        "qwen-3-6-35b-hibrido"
    );
    assert_eq!(switch_json["stopped_profile"]["port"], shared_port);

    let switched_ok = wait_until(Duration::from_secs(5), || async {
        let insts = mgr.list_instances().await;
        let qwen_stopped = insts
            .iter()
            .any(|i| i.profile_id == qwen.id && i.status == InstanceStatus::Stopped);
        let gemma_active = insts
            .iter()
            .any(|i| i.profile_id == gemma.id && i.status == InstanceStatus::Active);
        qwen_stopped && gemma_active
    })
    .await;
    assert!(
        switched_ok,
        "qwen must be stopped and gemma must become active"
    );

    server.stop().await;
    mgr.shutdown_all().await;
}

#[tokio::test]
async fn local_api_returns_expected_404_409_422_error_codes() {
    let dir = TempDir::new().unwrap();
    let mgr = make_manager(&dir);

    let m_shared = create_dummy_model(&dir, "shared.gguf", 4096);
    let m_cpu_huge = create_dummy_model(&dir, "cpu-huge.gguf", 4096);

    let aux1_port = free_ephemeral_port();
    let aux1 = mgr
        .create_profile(sample_input(
            "Aux One",
            Some("aux-one"),
            ProfileRole::Auxiliary,
            m_shared.clone(),
            aux1_port,
        ))
        .await
        .unwrap();

    // Duplicate config of aux1 on a different port
    let _aux_dup = mgr
        .create_profile(sample_input(
            "Aux Duplicate",
            Some("aux-dup"),
            ProfileRole::Auxiliary,
            m_shared.clone(),
            free_ephemeral_port(),
        ))
        .await
        .unwrap();

    // Profile whose port will be occupied externally
    let occupied_listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let occupied_port = occupied_listener.local_addr().unwrap().port();
    let _port_conflict = mgr
        .create_profile(sample_input(
            "Port Conflict",
            Some("port-conflict"),
            ProfileRole::Auxiliary,
            m_shared,
            occupied_port,
        ))
        .await
        .unwrap();

    // Profile with missing model file -> 422 FILE_NOT_FOUND
    let _missing_file = mgr
        .create_profile(sample_input(
            "Missing File",
            Some("missing-file"),
            ProfileRole::Auxiliary,
            dir.path().join("nope.gguf").to_string_lossy().into_owned(),
            free_ephemeral_port(),
        ))
        .await
        .unwrap();

    // Profile in CpuOnly with huge KV cache -> 422 RAM_INSUFFICIENT
    let mut huge_ram_input = sample_input(
        "Huge RAM",
        Some("huge-ram"),
        ProfileRole::Auxiliary,
        m_cpu_huge,
        free_ephemeral_port(),
    );
    huge_ram_input.processing_mode = ProcessingMode::CpuOnly;
    huge_ram_input.context_size = 1_048_576;
    huge_ram_input.parallel = Some(64);
    huge_ram_input.cache_type_k = Some(KvCacheType::F16);
    huge_ram_input.cache_type_v = Some(KvCacheType::F16);
    let _huge_ram = mgr.create_profile(huge_ram_input).await.unwrap();

    let server = LocalApiServer::new(Arc::clone(&mgr));
    let addr = server.start(0).await.unwrap();
    let client = reqwest::Client::new();

    // 404 Not Found
    for (method, path) in [
        ("GET", "/status/unknown-slug"),
        ("POST", "/start/unknown-slug"),
        ("POST", "/stop/unknown-slug"),
    ] {
        let resp = match method {
            "GET" => client
                .get(format!("http://{addr}{path}"))
                .send()
                .await
                .unwrap(),
            _ => client
                .post(format!("http://{addr}{path}"))
                .send()
                .await
                .unwrap(),
        };
        assert_eq!(resp.status(), StatusCode::NOT_FOUND, "{method} {path}");
        let body: Value = resp.json().await.unwrap();
        assert_eq!(body["code"], "PROFILE_NOT_FOUND");
    }

    // 409 Ambiguous slug on POST /start and POST /stop ("aux" matches aux-one & aux-dup)
    let amb_start = client
        .post(format!("http://{addr}/start/aux"))
        .send()
        .await
        .unwrap();
    assert_eq!(amb_start.status(), StatusCode::CONFLICT);
    assert_eq!(
        amb_start.json::<Value>().await.unwrap()["code"],
        "AMBIGUOUS_SLUG"
    );

    let amb_stop = client
        .post(format!("http://{addr}/stop/aux"))
        .send()
        .await
        .unwrap();
    assert_eq!(amb_stop.status(), StatusCode::CONFLICT);
    assert_eq!(
        amb_stop.json::<Value>().await.unwrap()["code"],
        "AMBIGUOUS_SLUG"
    );

    // 409 Port occupied externally
    let port_resp = client
        .post(format!("http://{addr}/start/port-conflict"))
        .send()
        .await
        .unwrap();
    assert_eq!(port_resp.status(), StatusCode::CONFLICT);
    let port_code = port_resp.json::<Value>().await.unwrap()["code"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        port_code == "PORT_IN_USE" || port_code == "PORT_IN_USE_EXTERNAL",
        "unexpected code: {port_code}"
    );
    drop(occupied_listener);

    // Start aux1, then try starting aux-dup -> 409 DUPLICATE_ACTIVE_CONFIG
    let ok_aux1 = client
        .post(format!("http://{addr}/start/{}", aux1.slug))
        .send()
        .await
        .unwrap();
    assert_eq!(ok_aux1.status(), StatusCode::OK);

    let dup_resp = client
        .post(format!("http://{addr}/start/aux-dup"))
        .send()
        .await
        .unwrap();
    assert_eq!(dup_resp.status(), StatusCode::CONFLICT);
    assert_eq!(
        dup_resp.json::<Value>().await.unwrap()["code"],
        "DUPLICATE_ACTIVE_CONFIG"
    );

    // 422 FILE_NOT_FOUND
    let missing_resp = client
        .post(format!("http://{addr}/start/missing-file"))
        .send()
        .await
        .unwrap();
    assert_eq!(missing_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        missing_resp.json::<Value>().await.unwrap()["code"],
        "FILE_NOT_FOUND"
    );

    // 422 RAM_INSUFFICIENT
    let ram_resp = client
        .post(format!("http://{addr}/start/huge-ram"))
        .send()
        .await
        .unwrap();
    assert_eq!(ram_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        ram_resp.json::<Value>().await.unwrap()["code"],
        "RAM_INSUFFICIENT"
    );

    server.stop().await;
    mgr.shutdown_all().await;
}
