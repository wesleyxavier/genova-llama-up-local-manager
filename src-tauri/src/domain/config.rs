use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;
pub const MIN_VRAM_CONTEXT_RESERVE_BYTES: u64 = 2 * 1024 * 1024 * 1024; // 2 GiB
pub const MIN_SHELL_LOG_BYTES: u64 = 1024 * 1024; // 1 MiB
pub const DEFAULT_MAX_SHELL_LOG_BYTES: u64 = 10 * 1024 * 1024; // 10 MiB
pub const DEFAULT_MAX_ROTATED_FILES: u8 = 5;
pub const DEFAULT_STARTUP_TIMEOUT_SECS: u32 = 120;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ApiErrorCode {
    ValidationError,
    ProfileNotFound,
    DefaultProfileProtected,
    DuplicateProfileName,
    InstanceAlreadyActive,
    DuplicateActiveConfig,
    PortInUse,
    VramReadFailed,
    VramInsufficient,
    FileNotFound,
    ProcessSpawnFailed,
    StorageError,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ApiError {
    pub code: ApiErrorCode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<HashMap<String, Value>>,
}

impl ApiError {
    pub fn new(code: ApiErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            field: None,
            message: message.into(),
            details: None,
        }
    }

    pub fn validation(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: ApiErrorCode::ValidationError,
            field: Some(field.into()),
            message: message.into(),
            details: None,
        }
    }

    pub fn with_details(mut self, details: HashMap<String, Value>) -> Self {
        self.details = Some(details);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppSettings {
    pub schema_version: u32,
    pub autostart_enabled: bool,
    pub minimize_to_tray_on_close: bool,
    pub max_shell_log_bytes: u64,
    pub max_rotated_files: u8,
    pub startup_timeout_secs: u32,
    pub vram_context_reserve_bytes: u64,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            autostart_enabled: false,
            minimize_to_tray_on_close: true,
            max_shell_log_bytes: DEFAULT_MAX_SHELL_LOG_BYTES,
            max_rotated_files: DEFAULT_MAX_ROTATED_FILES,
            startup_timeout_secs: DEFAULT_STARTUP_TIMEOUT_SECS,
            vram_context_reserve_bytes: MIN_VRAM_CONTEXT_RESERVE_BYTES,
        }
    }
}

impl AppSettings {
    pub fn validate(&self) -> Result<(), ApiError> {
        if self.vram_context_reserve_bytes < MIN_VRAM_CONTEXT_RESERVE_BYTES {
            return Err(ApiError::validation(
                "vram_context_reserve_bytes",
                "A reserva mínima de VRAM para contexto não pode ser inferior a 2 GB.",
            ));
        }
        if self.max_shell_log_bytes < MIN_SHELL_LOG_BYTES {
            return Err(ApiError::validation(
                "max_shell_log_bytes",
                "O limite de tamanho de log por instância deve ser de pelo menos 1 MB.",
            ));
        }
        if !(1..=20).contains(&self.max_rotated_files) {
            return Err(ApiError::validation(
                "max_rotated_files",
                "A quantidade de arquivos rotacionados deve estar entre 1 e 20.",
            ));
        }
        if !(15..=600).contains(&self.startup_timeout_secs) {
            return Err(ApiError::validation(
                "startup_timeout_secs",
                "O tempo limite de inicialização deve estar entre 15 e 600 segundos.",
            ));
        }
        Ok(())
    }
}

/// Migrates raw persisted config JSON from older schemas (or missing version) to `CURRENT_SCHEMA_VERSION`.
/// Returns `(migrated_value, did_migrate)`.
pub fn migrate_config_json(mut raw: Value) -> Result<(Value, bool), ApiError> {
    let obj = raw.as_object_mut().ok_or_else(|| {
        ApiError::new(
            ApiErrorCode::StorageError,
            "Arquivo de configuração inválido: raiz deve ser um objeto JSON.",
        )
    })?;

    let version = obj
        .get("schema_version")
        .and_then(|v| v.as_u64())
        .or_else(|| {
            obj.get("settings")
                .and_then(|s| s.get("schema_version"))
                .and_then(|v| v.as_u64())
        })
        .unwrap_or(0) as u32;

    if version > CURRENT_SCHEMA_VERSION {
        return Err(ApiError::new(
            ApiErrorCode::StorageError,
            format!(
                "Versão de schema ({version}) mais nova que a suportada ({CURRENT_SCHEMA_VERSION})."
            ),
        ));
    }

    if version == CURRENT_SCHEMA_VERSION {
        return Ok((raw, false));
    }

    let settings_val = obj
        .entry("settings")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Some(settings_obj) = settings_val.as_object_mut() {
        let defaults = serde_json::to_value(AppSettings::default())
            .map_err(|e| ApiError::new(ApiErrorCode::StorageError, e.to_string()))?;
        if let Some(default_map) = defaults.as_object() {
            for (k, v) in default_map {
                settings_obj.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        settings_obj.insert(
            "schema_version".to_string(),
            Value::from(CURRENT_SCHEMA_VERSION),
        );
    }
    obj.insert(
        "schema_version".to_string(),
        Value::from(CURRENT_SCHEMA_VERSION),
    );

    if let Some(profiles) = obj.get_mut("profiles").and_then(|p| p.as_array_mut()) {
        for p in profiles {
            if let Some(p_obj) = p.as_object_mut() {
                p_obj
                    .entry("processing_mode")
                    .or_insert_with(|| Value::String("gpu".to_string()));
                p_obj.entry("threads").or_insert(Value::Null);
                p_obj.entry("flash_attention").or_insert(Value::Bool(false));
                p_obj
                    .entry("allow_network_exposure")
                    .or_insert(Value::Bool(false));
                p_obj
                    .entry("extra_args")
                    .or_insert_with(|| Value::Array(Vec::new()));
            }
        }
    }

    Ok((raw, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn default_settings_enforce_privacy_and_floor_constraints() {
        let s = AppSettings::default();
        assert_eq!(s.schema_version, CURRENT_SCHEMA_VERSION);
        assert!(!s.autostart_enabled, "autostart must be opt-in by default");
        assert!(s.minimize_to_tray_on_close);
        assert_eq!(s.max_shell_log_bytes, 10 * 1024 * 1024);
        assert_eq!(s.max_rotated_files, 5);
        assert_eq!(s.startup_timeout_secs, 120);
        assert_eq!(s.vram_context_reserve_bytes, MIN_VRAM_CONTEXT_RESERVE_BYTES);
        assert!(s.validate().is_ok());
    }

    #[test]
    fn settings_reject_reserve_below_2_gib() {
        let s = AppSettings {
            vram_context_reserve_bytes: MIN_VRAM_CONTEXT_RESERVE_BYTES - 1,
            ..Default::default()
        };
        let err = s.validate().unwrap_err();
        assert_eq!(err.code, ApiErrorCode::ValidationError);
        assert_eq!(err.field.as_deref(), Some("vram_context_reserve_bytes"));
    }

    #[test]
    fn settings_reject_out_of_range_values() {
        let s = AppSettings {
            max_shell_log_bytes: 512 * 1024,
            ..Default::default()
        };
        assert_eq!(
            s.validate().unwrap_err().field.as_deref(),
            Some("max_shell_log_bytes")
        );

        let s2 = AppSettings {
            max_rotated_files: 0,
            ..Default::default()
        };
        assert_eq!(
            s2.validate().unwrap_err().field.as_deref(),
            Some("max_rotated_files")
        );

        let s3 = AppSettings {
            startup_timeout_secs: 10,
            ..Default::default()
        };
        assert_eq!(
            s3.validate().unwrap_err().field.as_deref(),
            Some("startup_timeout_secs")
        );
    }

    #[test]
    fn migration_from_v0_fills_defaults_and_marks_migrated() {
        let v0 = json!({
            "profiles": [
                {
                    "id": "default",
                    "name": "Perfil Padrão",
                    "is_default": true,
                    "executable_path": "C:\\llama\\llama-server.exe",
                    "model_path": "D:\\models\\m.gguf",
                    "context_size": 4096,
                    "host": "127.0.0.1",
                    "port": 8080
                }
            ]
        });

        let (migrated, did_migrate) = migrate_config_json(v0).unwrap();
        assert!(did_migrate);
        assert_eq!(migrated["schema_version"], CURRENT_SCHEMA_VERSION);
        assert_eq!(migrated["settings"]["autostart_enabled"], false);
        assert_eq!(
            migrated["settings"]["vram_context_reserve_bytes"],
            MIN_VRAM_CONTEXT_RESERVE_BYTES
        );
        assert_eq!(migrated["profiles"][0]["processing_mode"], "gpu");
        assert_eq!(migrated["profiles"][0]["flash_attention"], false);
    }
}
