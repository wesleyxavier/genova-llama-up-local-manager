use crate::app::events::{InstanceState, InstanceStatus};
use crate::app::instance_manager::InstanceManager;
use crate::domain::config::{ApiError, ApiErrorCode};
use crate::domain::profile::{Profile, ProfileRole};
use axum::extract::{Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::{oneshot, Mutex};
use tokio::task::JoinHandle;

#[derive(Clone)]
struct LocalApiState {
    manager: Arc<InstanceManager>,
    switch_lock: Arc<Mutex<()>>,
}

struct RunningServer {
    addr: SocketAddr,
    shutdown_tx: oneshot::Sender<()>,
    handle: JoinHandle<()>,
}

/// Servidor HTTP loopback (`127.0.0.1`) opt-in para automação local.
pub struct LocalApiServer {
    manager: Arc<InstanceManager>,
    switch_lock: Arc<Mutex<()>>,
    running: Mutex<Option<RunningServer>>,
}

impl LocalApiServer {
    pub fn new(manager: Arc<InstanceManager>) -> Self {
        Self {
            manager,
            switch_lock: Arc::new(Mutex::new(())),
            running: Mutex::new(None),
        }
    }

    pub async fn bound_addr(&self) -> Option<SocketAddr> {
        self.running.lock().await.as_ref().map(|r| r.addr)
    }

    pub async fn is_running(&self) -> bool {
        self.running.lock().await.is_some()
    }

    /// Inicia o servidor vinculado estritamente a `127.0.0.1:{port}`.
    pub async fn start(&self, port: u16) -> Result<SocketAddr, ApiError> {
        let mut guard = self.running.lock().await;
        if let Some(existing) = guard.as_ref() {
            if port != 0 && existing.addr.port() == port {
                return Ok(existing.addr);
            }
            let prev = guard.take().unwrap();
            stop_running(prev).await;
        }

        let listener = bind_loopback_listener(port).await?;
        let running = spawn_server(
            listener,
            Arc::clone(&self.manager),
            Arc::clone(&self.switch_lock),
        )?;
        let addr = running.addr;
        *guard = Some(running);
        Ok(addr)
    }

    /// Para o servidor HTTP e aguarda a liberação do socket.
    pub async fn stop(&self) {
        let existing = self.running.lock().await.take();
        if let Some(srv) = existing {
            stop_running(srv).await;
        }
    }

    /// Aplica alterações de `local_api_enabled` e `local_api_port` em runtime.
    pub async fn reload(&self, enabled: bool, port: u16) -> Result<Option<SocketAddr>, ApiError> {
        if !enabled {
            self.stop().await;
            return Ok(None);
        }

        let mut guard = self.running.lock().await;
        if let Some(existing) = guard.as_ref() {
            if port != 0 && existing.addr.port() == port {
                return Ok(Some(existing.addr));
            }
        }

        // Vincula a nova porta antes de derrubar a antiga para não perder disponibilidade em erro.
        let listener = bind_loopback_listener(port).await?;
        if let Some(prev) = guard.take() {
            stop_running(prev).await;
        }

        let running = spawn_server(
            listener,
            Arc::clone(&self.manager),
            Arc::clone(&self.switch_lock),
        )?;
        let addr = running.addr;
        *guard = Some(running);
        Ok(Some(addr))
    }
}

async fn bind_loopback_listener(port: u16) -> Result<TcpListener, ApiError> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpListener::bind(addr).await.map_err(|err| {
        ApiError::new(
            ApiErrorCode::LocalApiBindFailed,
            format!("Não foi possível iniciar a API local em 127.0.0.1:{port}: {err}"),
        )
    })
}

fn spawn_server(
    listener: TcpListener,
    manager: Arc<InstanceManager>,
    switch_lock: Arc<Mutex<()>>,
) -> Result<RunningServer, ApiError> {
    let addr = listener.local_addr().map_err(|err| {
        ApiError::new(
            ApiErrorCode::LocalApiBindFailed,
            format!("Falha ao consultar endereço vinculado da API local: {err}"),
        )
    })?;

    let state = LocalApiState {
        manager,
        switch_lock,
    };
    let router = build_router(state);
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let handle = tokio::spawn(async move {
        let server = axum::serve(listener, router).with_graceful_shutdown(async move {
            let _ = shutdown_rx.await;
        });
        if let Err(err) = server.await {
            tracing::error!("Erro no servidor HTTP local: {err}");
        }
    });

    Ok(RunningServer {
        addr,
        shutdown_tx,
        handle,
    })
}

async fn stop_running(srv: RunningServer) {
    let _ = srv.shutdown_tx.send(());
    let mut handle = srv.handle;
    if tokio::time::timeout(Duration::from_millis(500), &mut handle)
        .await
        .is_err()
    {
        handle.abort();
        let _ = handle.await;
    }
}

fn build_router(state: LocalApiState) -> Router {
    Router::new()
        .route("/status", get(get_status))
        .route("/status/{slug}", get(get_status_by_slug))
        .route("/start/{slug}", post(post_start_by_slug))
        .route("/stop/{slug}", post(post_stop_by_slug))
        .fallback(route_not_found)
        .with_state(state)
}

#[derive(Debug, Serialize)]
struct LocalProfileStatus {
    id: String,
    slug: String,
    name: String,
    role: ProfileRole,
    status: InstanceStatus,
    status_pt: &'static str,
    port: u16,
    pid: Option<u32>,
}

#[derive(Debug, Serialize)]
struct StatusListResponse {
    principal: &'static str,
    active_principal: Option<LocalProfileStatus>,
    profiles: Vec<LocalProfileStatus>,
}

#[derive(Debug, Serialize)]
struct StartedProfileSummary {
    id: String,
    slug: String,
    name: String,
    port: u16,
    status: InstanceStatus,
}

#[derive(Debug, Serialize)]
struct StoppedProfileSummary {
    id: String,
    slug: String,
    name: String,
    port: u16,
}

#[derive(Debug, Serialize)]
struct StartResponse {
    ok: bool,
    started_profile: StartedProfileSummary,
    stopped_profile: Option<StoppedProfileSummary>,
}

#[derive(Debug, Serialize)]
struct StopProfileSummary {
    id: String,
    slug: String,
    name: String,
    status: InstanceStatus,
}

#[derive(Debug, Serialize)]
struct StopResponse {
    ok: bool,
    profile: StopProfileSummary,
    already_stopped: bool,
}

#[derive(Debug, Serialize)]
struct HttpErrorBody {
    code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<String>,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<HashMap<String, Value>>,
}

struct HttpApiError {
    status: StatusCode,
    body: Box<HttpErrorBody>,
}

impl HttpApiError {
    fn from_api_error(err: ApiError) -> Self {
        let status = match err.code {
            ApiErrorCode::ProfileNotFound => StatusCode::NOT_FOUND,
            ApiErrorCode::ValidationError
            | ApiErrorCode::FileNotFound
            | ApiErrorCode::RamInsufficient
            | ApiErrorCode::VramInsufficient => StatusCode::UNPROCESSABLE_ENTITY,
            ApiErrorCode::DuplicateProfileName
            | ApiErrorCode::DefaultProfileProtected
            | ApiErrorCode::InstanceAlreadyActive
            | ApiErrorCode::DuplicateActiveConfig
            | ApiErrorCode::PortInUse
            | ApiErrorCode::PortInUseExternal
            | ApiErrorCode::PrincipalAlreadyActive
            | ApiErrorCode::LocalApiBindFailed => StatusCode::CONFLICT,
            ApiErrorCode::ProcessSpawnFailed
            | ApiErrorCode::StorageError
            | ApiErrorCode::VramReadFailed => StatusCode::INTERNAL_SERVER_ERROR,
        };
        let code = serde_json::to_value(&err.code)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "INTERNAL_ERROR".to_string());
        Self {
            status,
            body: Box::new(HttpErrorBody {
                code,
                field: err.field,
                message: err.message,
                details: err.details,
            }),
        }
    }

    fn profile_not_found(slug: &str) -> Self {
        Self::from_api_error(ApiError::new(
            ApiErrorCode::ProfileNotFound,
            format!("Perfil '{slug}' não encontrado."),
        ))
    }

    fn ambiguous_slug(slug: &str, matches: &[Profile]) -> Self {
        let mut details = HashMap::new();
        let slugs: Vec<String> = matches.iter().map(|p| p.slug.clone()).collect();
        details.insert("matches".to_string(), json!(slugs));
        Self {
            status: StatusCode::CONFLICT,
            body: Box::new(HttpErrorBody {
                code: "AMBIGUOUS_SLUG".to_string(),
                field: Some("slug".to_string()),
                message: format!(
                    "O identificador '{slug}' corresponde a múltiplos perfis: {}.",
                    slugs.join(", ")
                ),
                details: Some(details),
            }),
        }
    }
}

struct JsonUtf8<T>(StatusCode, T);

impl<T: Serialize> IntoResponse for JsonUtf8<T> {
    fn into_response(self) -> Response {
        match serde_json::to_vec(&self.1) {
            Ok(bytes) => {
                let mut res = (self.0, bytes).into_response();
                res.headers_mut().insert(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("application/json; charset=utf-8"),
                );
                res
            }
            Err(err) => {
                let fallback = serde_json::to_vec(&HttpErrorBody {
                    code: "INTERNAL_ERROR".to_string(),
                    field: None,
                    message: format!("Falha ao serializar resposta JSON: {err}"),
                    details: None,
                })
                .unwrap_or_default();
                let mut res = (StatusCode::INTERNAL_SERVER_ERROR, fallback).into_response();
                res.headers_mut().insert(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("application/json; charset=utf-8"),
                );
                res
            }
        }
    }
}

impl IntoResponse for HttpApiError {
    fn into_response(self) -> Response {
        JsonUtf8(self.status, self.body).into_response()
    }
}

enum SlugTarget {
    Profile(Box<Profile>),
    PrincipalAlias,
}

fn resolve_slug(
    profiles: &[Profile],
    raw: &str,
    allow_principal_alias: bool,
) -> Result<SlugTarget, HttpApiError> {
    let needle = raw.trim();
    if needle.is_empty() {
        return Err(HttpApiError::profile_not_found(raw));
    }

    if let Some(exact_slug) = profiles
        .iter()
        .find(|p| p.slug.eq_ignore_ascii_case(needle))
    {
        return Ok(SlugTarget::Profile(Box::new(exact_slug.clone())));
    }

    if let Some(exact_id) = profiles.iter().find(|p| p.id == needle) {
        return Ok(SlugTarget::Profile(Box::new(exact_id.clone())));
    }

    if allow_principal_alias && needle.eq_ignore_ascii_case("principal") {
        return Ok(SlugTarget::PrincipalAlias);
    }

    let needle_lower = needle.to_ascii_lowercase();
    let prefix_matches: Vec<Profile> = profiles
        .iter()
        .filter(|p| p.slug.to_ascii_lowercase().starts_with(&needle_lower))
        .cloned()
        .collect();

    match prefix_matches.len() {
        0 => Err(HttpApiError::profile_not_found(raw)),
        1 => Ok(SlugTarget::Profile(Box::new(
            prefix_matches.into_iter().next().unwrap(),
        ))),
        _ => Err(HttpApiError::ambiguous_slug(raw, &prefix_matches)),
    }
}

fn status_pt(status: InstanceStatus) -> &'static str {
    match status {
        InstanceStatus::Stopped => "parado",
        InstanceStatus::Starting => "iniciando",
        InstanceStatus::Active => "ativo",
        InstanceStatus::Restarting => "reiniciando",
        InstanceStatus::Error => "erro",
        InstanceStatus::Stopping => "encerrando",
    }
}

fn is_busy_status(status: InstanceStatus) -> bool {
    matches!(
        status,
        InstanceStatus::Active
            | InstanceStatus::Starting
            | InstanceStatus::Restarting
            | InstanceStatus::Stopping
    )
}

fn build_profile_status(profile: &Profile, state: Option<&InstanceState>) -> LocalProfileStatus {
    let status = state.map(|s| s.status).unwrap_or(InstanceStatus::Stopped);
    let pid = state.and_then(|s| s.pid);
    LocalProfileStatus {
        id: profile.id.clone(),
        slug: profile.slug.clone(),
        name: profile.name.clone(),
        role: profile.role,
        status,
        status_pt: status_pt(status),
        port: profile.port,
        pid,
    }
}

fn find_active_principal(
    profiles: &[Profile],
    instances: &[InstanceState],
) -> Option<LocalProfileStatus> {
    let mut busy_principals: Vec<LocalProfileStatus> = profiles
        .iter()
        .filter(|p| p.role == ProfileRole::Principal)
        .filter_map(|p| {
            let st = instances.iter().find(|i| i.profile_id == p.id);
            let status = st.map(|i| i.status).unwrap_or(InstanceStatus::Stopped);
            if is_busy_status(status) {
                Some(build_profile_status(p, st))
            } else {
                None
            }
        })
        .collect();

    if let Some(pos) = busy_principals
        .iter()
        .position(|p| p.status == InstanceStatus::Active)
    {
        return Some(busy_principals.swap_remove(pos));
    }
    busy_principals.into_iter().next()
}

async fn route_not_found() -> Response {
    HttpApiError {
        status: StatusCode::NOT_FOUND,
        body: Box::new(HttpErrorBody {
            code: "ROUTE_NOT_FOUND".to_string(),
            field: None,
            message: "Endpoint não encontrado.".to_string(),
            details: None,
        }),
    }
    .into_response()
}

async fn get_status(State(state): State<LocalApiState>) -> Response {
    let profiles = state.manager.list_profiles().await;
    let instances = state.manager.list_instances().await;

    let profile_statuses: Vec<LocalProfileStatus> = profiles
        .iter()
        .map(|p| {
            let inst = instances.iter().find(|i| i.profile_id == p.id);
            build_profile_status(p, inst)
        })
        .collect();

    let active_principal = find_active_principal(&profiles, &instances);
    let principal = active_principal
        .as_ref()
        .map(|p| p.status_pt)
        .unwrap_or("parado");

    JsonUtf8(
        StatusCode::OK,
        StatusListResponse {
            principal,
            active_principal,
            profiles: profile_statuses,
        },
    )
    .into_response()
}

async fn get_status_by_slug(
    State(state): State<LocalApiState>,
    Path(slug): Path<String>,
) -> Result<Response, HttpApiError> {
    let profiles = state.manager.list_profiles().await;
    let instances = state.manager.list_instances().await;
    let active_principal = find_active_principal(&profiles, &instances);
    let principal_status = active_principal
        .as_ref()
        .map(|p| p.status_pt)
        .unwrap_or("parado");

    match resolve_slug(&profiles, &slug, true)? {
        SlugTarget::PrincipalAlias => {
            let mut body = Map::new();
            body.insert("principal".to_string(), json!(principal_status));
            body.insert(
                "profile".to_string(),
                active_principal
                    .map(|p| serde_json::to_value(p).unwrap_or(Value::Null))
                    .unwrap_or(Value::Null),
            );
            Ok(JsonUtf8(StatusCode::OK, Value::Object(body)).into_response())
        }
        SlugTarget::Profile(profile) => {
            let inst = instances.iter().find(|i| i.profile_id == profile.id);
            let prof_status = build_profile_status(&profile, inst);
            let mut body = Map::new();
            body.insert(slug, json!(prof_status.status_pt));
            body.insert("principal".to_string(), json!(principal_status));
            body.insert(
                "profile".to_string(),
                serde_json::to_value(prof_status).unwrap_or(Value::Null),
            );
            Ok(JsonUtf8(StatusCode::OK, Value::Object(body)).into_response())
        }
    }
}

async fn post_start_by_slug(
    State(state): State<LocalApiState>,
    Path(slug): Path<String>,
) -> Result<Response, HttpApiError> {
    let _switch_guard = state.switch_lock.lock().await;

    let profiles = state.manager.list_profiles().await;
    let target = match resolve_slug(&profiles, &slug, false)? {
        SlugTarget::Profile(p) => p,
        SlugTarget::PrincipalAlias => return Err(HttpApiError::profile_not_found(&slug)),
    };

    let instances_before = state.manager.list_instances().await;
    let previous_principal = if target.role == ProfileRole::Principal {
        find_active_principal(&profiles, &instances_before).and_then(|p| {
            if p.id != target.id {
                Some(StoppedProfileSummary {
                    id: p.id,
                    slug: p.slug,
                    name: p.name,
                    port: p.port,
                })
            } else {
                None
            }
        })
    } else {
        None
    };

    let started_state = state
        .manager
        .start_instance(&target.id, true)
        .await
        .map_err(HttpApiError::from_api_error)?;

    let stopped_profile = match previous_principal {
        Some(prev) => {
            let instances_after = state.manager.list_instances().await;
            let was_stopped = instances_after
                .iter()
                .find(|i| i.profile_id == prev.id)
                .map(|i| !is_busy_status(i.status))
                .unwrap_or(true);
            if was_stopped {
                Some(prev)
            } else {
                None
            }
        }
        None => None,
    };

    Ok(JsonUtf8(
        StatusCode::OK,
        StartResponse {
            ok: true,
            started_profile: StartedProfileSummary {
                id: target.id,
                slug: target.slug,
                name: target.name,
                port: target.port,
                status: started_state.status,
            },
            stopped_profile,
        },
    )
    .into_response())
}

async fn post_stop_by_slug(
    State(state): State<LocalApiState>,
    Path(slug): Path<String>,
) -> Result<Response, HttpApiError> {
    let _switch_guard = state.switch_lock.lock().await;

    let profiles = state.manager.list_profiles().await;
    let target = match resolve_slug(&profiles, &slug, false)? {
        SlugTarget::Profile(p) => p,
        SlugTarget::PrincipalAlias => return Err(HttpApiError::profile_not_found(&slug)),
    };

    let instances_before = state.manager.list_instances().await;
    let already_stopped = instances_before
        .iter()
        .find(|i| i.profile_id == target.id)
        .map(|i| i.status == InstanceStatus::Stopped)
        .unwrap_or(true);

    let stopped_state = state
        .manager
        .stop_instance(&target.id)
        .await
        .map_err(HttpApiError::from_api_error)?;

    Ok(JsonUtf8(
        StatusCode::OK,
        StopResponse {
            ok: true,
            profile: StopProfileSummary {
                id: target.id,
                slug: target.slug,
                name: target.name,
                status: stopped_state.status,
            },
            already_stopped,
        },
    )
    .into_response())
}
