use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

pub const CURRENT_SCHEMA_VERSION: u32 = 2;
pub const MIN_VRAM_CONTEXT_RESERVE_BYTES: u64 = 2 * 1024 * 1024 * 1024; // 2 GiB
pub const DEFAULT_VRAM_TOLERANCE_BYTES: u64 = 500 * 1024 * 1024; // 500 MiB
pub const MIN_SHELL_LOG_BYTES: u64 = 1024 * 1024; // 1 MiB
pub const DEFAULT_MAX_SHELL_LOG_BYTES: u64 = 10 * 1024 * 1024; // 10 MiB
pub const DEFAULT_MAX_ROTATED_FILES: u8 = 5;
pub const DEFAULT_STARTUP_TIMEOUT_SECS: u32 = 120;
pub const DEFAULT_LOCAL_API_PORT: u16 = 11440;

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
    PortInUseExternal,
    VramReadFailed,
    VramInsufficient,
    RamInsufficient,
    PrincipalAlreadyActive,
    LocalApiBindFailed,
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
    pub global_executable_path: String,
    pub autostart_enabled: bool,
    pub minimize_to_tray_on_close: bool,
    pub vram_context_reserve_bytes: u64,
    pub vram_tolerance_bytes: u64,
    pub startup_timeout_secs: u32,
    pub max_shell_log_bytes: u64,
    pub max_rotated_files: u8,
    pub local_api_enabled: bool,
    pub local_api_port: u16,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            global_executable_path: String::new(),
            autostart_enabled: false,
            minimize_to_tray_on_close: true,
            vram_context_reserve_bytes: MIN_VRAM_CONTEXT_RESERVE_BYTES,
            vram_tolerance_bytes: DEFAULT_VRAM_TOLERANCE_BYTES,
            startup_timeout_secs: DEFAULT_STARTUP_TIMEOUT_SECS,
            max_shell_log_bytes: DEFAULT_MAX_SHELL_LOG_BYTES,
            max_rotated_files: DEFAULT_MAX_ROTATED_FILES,
            local_api_enabled: false,
            local_api_port: DEFAULT_LOCAL_API_PORT,
        }
    }
}

impl AppSettings {
    pub fn validate(&self) -> Result<(), ApiError> {
        if !self.global_executable_path.is_empty() && self.global_executable_path.trim().is_empty()
        {
            return Err(ApiError::validation(
                "global_executable_path",
                "O caminho do executável global não pode conter apenas espaços.",
            ));
        }
        if self.vram_context_reserve_bytes < MIN_VRAM_CONTEXT_RESERVE_BYTES {
            return Err(ApiError::validation(
                "vram_context_reserve_bytes",
                "A reserva mínima de VRAM para contexto não pode ser inferior a 2 GB.",
            ));
        }
        if self.vram_tolerance_bytes > self.vram_context_reserve_bytes {
            return Err(ApiError::validation(
                "vram_tolerance_bytes",
                "A tolerância de VRAM não pode exceder a reserva configurada.",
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
        if self.local_api_port < 1024 {
            return Err(ApiError::validation(
                "local_api_port",
                "A porta da API local deve estar entre 1024 e 65535.",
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

    promote_common_executable(obj);

    if let Some(profiles) = obj.get_mut("profiles").and_then(|p| p.as_array_mut()) {
        let mut used_slugs = HashSet::new();
        for p in profiles {
            if let Some(p_obj) = p.as_object_mut() {
                apply_profile_v2_defaults(p_obj, &mut used_slugs);
                migrate_profile_extra_args(p_obj);
            }
        }
    }

    Ok((raw, true))
}

fn promote_common_executable(obj: &mut Map<String, Value>) {
    let common_exe = {
        let Some(profiles) = obj.get("profiles").and_then(|p| p.as_array()) else {
            return;
        };
        if profiles.is_empty() {
            return;
        }
        let mut first: Option<String> = None;
        for p in profiles {
            let exe = p
                .get("executable_path")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("");
            if exe.is_empty() {
                return;
            }
            match &first {
                None => first = Some(exe.to_string()),
                Some(prev) if prev.eq_ignore_ascii_case(exe) => {}
                Some(_) => return,
            }
        }
        first
    };

    let Some(common_exe) = common_exe else {
        return;
    };

    let global_is_empty_or_matches = obj
        .get("settings")
        .and_then(|s| s.get("global_executable_path"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .is_none_or(|g| g.is_empty() || g.eq_ignore_ascii_case(&common_exe));

    if !global_is_empty_or_matches {
        return;
    }

    if let Some(settings_obj) = obj.get_mut("settings").and_then(|s| s.as_object_mut()) {
        settings_obj.insert(
            "global_executable_path".to_string(),
            Value::String(common_exe),
        );
    }

    if let Some(profiles) = obj.get_mut("profiles").and_then(|p| p.as_array_mut()) {
        for p in profiles {
            if let Some(p_obj) = p.as_object_mut() {
                p_obj.insert("executable_path".to_string(), Value::Null);
            }
        }
    }
}

fn apply_profile_v2_defaults(p_obj: &mut Map<String, Value>, used_slugs: &mut HashSet<String>) {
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

    p_obj
        .entry("role")
        .or_insert_with(|| Value::String("principal".to_string()));
    p_obj.entry("start_with_app").or_insert(Value::Bool(false));
    p_obj.entry("warmup").or_insert(Value::Bool(true));
    p_obj.entry("mmproj_cpu").or_insert(Value::Bool(false));
    p_obj.entry("jinja").or_insert(Value::Bool(false));

    let existing_slug = p_obj
        .get("slug")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let name = p_obj
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let id = p_obj
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let base_source = existing_slug
        .as_deref()
        .unwrap_or(if name.trim().is_empty() { &id } else { &name });
    let slug = unique_slug(base_source, &id, used_slugs);
    p_obj.insert("slug".to_string(), Value::String(slug));
}

fn sanitize_slug(input: &str) -> String {
    let mut out = String::with_capacity(input.len().min(64));
    let mut prev_dash = true;
    for ch in input.chars() {
        let mapped = match ch {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => {
                Some('a')
            }
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => Some('e'),
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => Some('i'),
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => Some('o'),
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => Some('u'),
            'ç' | 'Ç' => Some('c'),
            'ñ' | 'Ñ' => Some('n'),
            'ý' | 'ÿ' | 'Ý' => Some('y'),
            c if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
            _ => None,
        };
        if let Some(c) = mapped {
            out.push(c);
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-');
    let mut clipped: String = trimmed.chars().take(64).collect();
    while clipped.ends_with('-') {
        clipped.pop();
    }
    clipped
}

fn unique_slug(source: &str, fallback_id: &str, used_slugs: &mut HashSet<String>) -> String {
    let mut base = sanitize_slug(source);
    if base.is_empty() {
        base = sanitize_slug(fallback_id);
    }
    if base.is_empty() {
        base = "perfil".to_string();
    }

    if used_slugs.insert(base.clone()) {
        return base;
    }

    let mut counter = 2usize;
    loop {
        let suffix = format!("-{counter}");
        let max_base = 64usize.saturating_sub(suffix.len());
        let mut prefix: String = base.chars().take(max_base).collect();
        while prefix.ends_with('-') {
            prefix.pop();
        }
        let candidate = if prefix.is_empty() {
            format!("perfil{suffix}")
        } else {
            format!("{prefix}{suffix}")
        };
        if used_slugs.insert(candidate.clone()) {
            return candidate;
        }
        counter += 1;
    }
}

fn take_flag_value<'a>(
    inline_val: Option<&'a str>,
    args: &'a [String],
    index: usize,
) -> Option<(&'a str, usize)> {
    if let Some(v) = inline_val {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            return Some((trimmed, 1));
        }
        return None;
    }
    args.get(index + 1).map(|v| (v.as_str().trim(), 2))
}

fn normalize_enum<'a>(val: &str, allowed: &[&'a str]) -> Option<&'a str> {
    allowed
        .iter()
        .copied()
        .find(|candidate| val.eq_ignore_ascii_case(candidate))
}

fn migrate_profile_extra_args(p_obj: &mut Map<String, Value>) {
    let args: Vec<String> = p_obj
        .get("extra_args")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    if args.is_empty() {
        return;
    }

    let mut remaining: Vec<Value> = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let token = args[i].trim();
        if token.is_empty() {
            i += 1;
            continue;
        }

        let (flag, inline_val) = match token.split_once('=') {
            Some((f, v)) => (f.trim(), Some(v)),
            None => (token, None),
        };
        let flag_lower = flag.to_ascii_lowercase();

        match flag_lower.as_str() {
            "-cmoe" | "--cpu-moe" => {
                p_obj.insert(
                    "processing_mode".to_string(),
                    Value::String("hybrid".to_string()),
                );
                i += 1;
                continue;
            }
            "--no-mmproj-offload" => {
                p_obj.insert("mmproj_cpu".to_string(), Value::Bool(true));
                i += 1;
                continue;
            }
            "--no-warmup" => {
                p_obj.insert("warmup".to_string(), Value::Bool(false));
                i += 1;
                continue;
            }
            "--no-reasoning-preserve" => {
                p_obj.insert("reasoning_preserve".to_string(), Value::Bool(false));
                i += 1;
                continue;
            }
            "--jinja" => {
                p_obj.insert("jinja".to_string(), Value::Bool(true));
                i += 1;
                continue;
            }
            "--embedding" | "--embeddings" => {
                p_obj.insert("role".to_string(), Value::String("embedding".to_string()));
                i += 1;
                continue;
            }
            "--metrics" => {
                i += 1;
                continue;
            }
            "-fa" | "--flash-attn" => {
                if let Some(v) = inline_val {
                    if let Some(b) = parse_bool_token(v) {
                        p_obj.insert("flash_attention".to_string(), Value::Bool(b));
                        i += 1;
                        continue;
                    }
                } else if let Some(next) = args.get(i + 1) {
                    if let Some(b) = parse_bool_token(next.trim()) {
                        p_obj.insert("flash_attention".to_string(), Value::Bool(b));
                        i += 2;
                        continue;
                    }
                }
                p_obj.insert("flash_attention".to_string(), Value::Bool(true));
                i += 1;
                continue;
            }
            "--cache-type-k" | "-ctk" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Some(norm) = normalize_enum(val, &["f16", "bf16", "q8_0", "q4_0"]) {
                        p_obj.insert("cache_type_k".to_string(), Value::String(norm.to_string()));
                        i += step;
                        continue;
                    }
                }
            }
            "--cache-type-v" | "-ctv" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Some(norm) = normalize_enum(val, &["f16", "bf16", "q8_0", "q4_0"]) {
                        p_obj.insert("cache_type_v".to_string(), Value::String(norm.to_string()));
                        i += step;
                        continue;
                    }
                }
            }
            "--moe-cache-mib" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Ok(num) = val.parse::<u32>() {
                        p_obj.insert("moe_cache_mib".to_string(), Value::from(num));
                        i += step;
                        continue;
                    }
                }
            }
            "--model-draft" | "-md" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if !val.is_empty() {
                        p_obj.insert(
                            "draft_model_path".to_string(),
                            Value::String(val.to_string()),
                        );
                        i += step;
                        continue;
                    }
                }
            }
            "-ngld" | "--n-gpu-layers-draft" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Ok(num) = val.parse::<u16>() {
                        p_obj.insert("draft_ngl".to_string(), Value::from(num));
                        i += step;
                        continue;
                    }
                }
            }
            "--spec-type" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if !val.is_empty() {
                        p_obj.insert("spec_type".to_string(), Value::String(val.to_string()));
                        i += step;
                        continue;
                    }
                }
            }
            "--spec-draft-n-max" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Ok(num) = val.parse::<u16>() {
                        p_obj.insert("spec_draft_n_max".to_string(), Value::from(num));
                        i += step;
                        continue;
                    }
                }
            }
            "--mmproj" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if !val.is_empty() {
                        p_obj.insert("mmproj_path".to_string(), Value::String(val.to_string()));
                        i += step;
                        continue;
                    }
                }
            }
            "--parallel" | "-np" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Ok(num) = val.parse::<i16>() {
                        p_obj.insert("parallel".to_string(), Value::from(num));
                        i += step;
                        continue;
                    }
                }
            }
            "--fit" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Some(norm) = normalize_enum(val, &["on", "off"]) {
                        p_obj.insert("fit".to_string(), Value::String(norm.to_string()));
                        i += step;
                        continue;
                    }
                }
            }
            "-b" | "--batch-size" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Ok(num) = val.parse::<u32>() {
                        p_obj.insert("batch_size".to_string(), Value::from(num));
                        i += step;
                        continue;
                    }
                }
            }
            "-ub" | "--ubatch-size" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Ok(num) = val.parse::<u32>() {
                        p_obj.insert("ubatch_size".to_string(), Value::from(num));
                        i += step;
                        continue;
                    }
                }
            }
            "--reasoning-budget" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Ok(num) = val.parse::<i32>() {
                        p_obj.insert("reasoning_budget".to_string(), Value::from(num));
                        i += step;
                        continue;
                    }
                }
            }
            "--temp" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Ok(num) = val.parse::<f64>() {
                        if let Some(n) = serde_json::Number::from_f64(num) {
                            p_obj.insert("temp".to_string(), Value::Number(n));
                            i += step;
                            continue;
                        }
                    }
                }
            }
            "--top-p" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Ok(num) = val.parse::<f64>() {
                        if let Some(n) = serde_json::Number::from_f64(num) {
                            p_obj.insert("top_p".to_string(), Value::Number(n));
                            i += step;
                            continue;
                        }
                    }
                }
            }
            "--top-k" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Ok(num) = val.parse::<u32>() {
                        p_obj.insert("top_k".to_string(), Value::from(num));
                        i += step;
                        continue;
                    }
                }
            }
            "--seed" | "-s" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Ok(num) = val.parse::<i64>() {
                        p_obj.insert("seed".to_string(), Value::from(num));
                        i += step;
                        continue;
                    }
                }
            }
            "--load-mode" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Some(norm) = normalize_enum(val, &["auto", "mmap", "none"]) {
                        p_obj.insert("load_mode".to_string(), Value::String(norm.to_string()));
                        i += step;
                        continue;
                    }
                }
            }
            "--alias" | "-a" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if !val.is_empty() {
                        p_obj.insert("alias".to_string(), Value::String(val.to_string()));
                        i += step;
                        continue;
                    }
                }
            }
            "--pooling" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Some(norm) =
                        normalize_enum(val, &["none", "mean", "cls", "last", "rank"])
                    {
                        p_obj.insert("pooling".to_string(), Value::String(norm.to_string()));
                        i += step;
                        continue;
                    }
                }
            }
            "-c" | "--ctx-size" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Ok(num) = val.parse::<u32>() {
                        p_obj.insert("context_size".to_string(), Value::from(num));
                        i += step;
                        continue;
                    }
                }
            }
            "-t" | "--threads" => {
                if let Some((val, step)) = take_flag_value(inline_val, &args, i) {
                    if let Ok(num) = val.parse::<u16>() {
                        p_obj.insert("threads".to_string(), Value::from(num));
                        i += step;
                        continue;
                    }
                }
            }
            _ => {}
        }

        remaining.push(Value::String(args[i].clone()));
        i += 1;
    }

    p_obj.insert("extra_args".to_string(), Value::Array(remaining));
}

fn parse_bool_token(s: &str) -> Option<bool> {
    if s.eq_ignore_ascii_case("on") || s.eq_ignore_ascii_case("true") || s == "1" {
        Some(true)
    } else if s.eq_ignore_ascii_case("off") || s.eq_ignore_ascii_case("false") || s == "0" {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn default_settings_enforce_privacy_and_floor_constraints() {
        let s = AppSettings::default();
        assert_eq!(CURRENT_SCHEMA_VERSION, 2);
        assert_eq!(s.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(s.global_executable_path, "");
        assert!(!s.autostart_enabled, "autostart must be opt-in by default");
        assert!(s.minimize_to_tray_on_close);
        assert_eq!(s.max_shell_log_bytes, 10 * 1024 * 1024);
        assert_eq!(s.max_rotated_files, 5);
        assert_eq!(s.startup_timeout_secs, 120);
        assert_eq!(s.vram_context_reserve_bytes, MIN_VRAM_CONTEXT_RESERVE_BYTES);
        assert_eq!(s.vram_tolerance_bytes, 500 * 1024 * 1024);
        assert!(!s.local_api_enabled, "local API must be opt-in by default");
        assert_eq!(s.local_api_port, 11440);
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
    fn settings_reject_tolerance_above_reserve() {
        let s = AppSettings {
            vram_tolerance_bytes: MIN_VRAM_CONTEXT_RESERVE_BYTES + 1,
            ..Default::default()
        };
        let err = s.validate().unwrap_err();
        assert_eq!(err.code, ApiErrorCode::ValidationError);
        assert_eq!(err.field.as_deref(), Some("vram_tolerance_bytes"));

        let s_ok = AppSettings {
            vram_tolerance_bytes: MIN_VRAM_CONTEXT_RESERVE_BYTES,
            ..Default::default()
        };
        assert!(s_ok.validate().is_ok());
    }

    #[test]
    fn settings_reject_invalid_local_api_port_and_blank_global_exe() {
        let s_port = AppSettings {
            local_api_enabled: true,
            local_api_port: 1023,
            ..Default::default()
        };
        let err = s_port.validate().unwrap_err();
        assert_eq!(err.code, ApiErrorCode::ValidationError);
        assert_eq!(err.field.as_deref(), Some("local_api_port"));

        let s_port_ok = AppSettings {
            local_api_enabled: true,
            local_api_port: 1024,
            ..Default::default()
        };
        assert!(s_port_ok.validate().is_ok());

        let s_blank_exe = AppSettings {
            global_executable_path: "   ".to_string(),
            ..Default::default()
        };
        let err_exe = s_blank_exe.validate().unwrap_err();
        assert_eq!(err_exe.code, ApiErrorCode::ValidationError);
        assert_eq!(err_exe.field.as_deref(), Some("global_executable_path"));

        let s_exe_ok = AppSettings {
            global_executable_path: "C:\\llama\\llama-server.exe".to_string(),
            ..Default::default()
        };
        assert!(s_exe_ok.validate().is_ok());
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

        let s2_max = AppSettings {
            max_rotated_files: 21,
            ..Default::default()
        };
        assert_eq!(
            s2_max.validate().unwrap_err().field.as_deref(),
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

        let s3_max = AppSettings {
            startup_timeout_secs: 601,
            ..Default::default()
        };
        assert_eq!(
            s3_max.validate().unwrap_err().field.as_deref(),
            Some("startup_timeout_secs")
        );
    }

    #[test]
    fn new_v2_api_error_codes_serialize_in_screaming_snake_case() {
        assert_eq!(
            serde_json::to_value(ApiErrorCode::PortInUseExternal).unwrap(),
            json!("PORT_IN_USE_EXTERNAL")
        );
        assert_eq!(
            serde_json::to_value(ApiErrorCode::RamInsufficient).unwrap(),
            json!("RAM_INSUFFICIENT")
        );
        assert_eq!(
            serde_json::to_value(ApiErrorCode::PrincipalAlreadyActive).unwrap(),
            json!("PRINCIPAL_ALREADY_ACTIVE")
        );
        assert_eq!(
            serde_json::to_value(ApiErrorCode::LocalApiBindFailed).unwrap(),
            json!("LOCAL_API_BIND_FAILED")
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
        assert_eq!(
            migrated["settings"]["vram_tolerance_bytes"],
            500 * 1024 * 1024
        );
        assert_eq!(migrated["settings"]["local_api_enabled"], false);
        assert_eq!(migrated["settings"]["local_api_port"], 11440);
        assert_eq!(
            migrated["settings"]["global_executable_path"],
            "C:\\llama\\llama-server.exe"
        );
        assert_eq!(migrated["profiles"][0]["executable_path"], Value::Null);
        assert_eq!(migrated["profiles"][0]["processing_mode"], "gpu");
        assert_eq!(migrated["profiles"][0]["flash_attention"], false);
        assert_eq!(migrated["profiles"][0]["role"], "principal");
        assert_eq!(migrated["profiles"][0]["slug"], "perfil-padrao");
    }

    #[test]
    fn migration_v1_to_v2_promotes_common_executable_and_generates_unique_slugs() {
        let v1 = json!({
            "schema_version": 1,
            "settings": {
                "schema_version": 1,
                "autostart_enabled": false,
                "minimize_to_tray_on_close": true,
                "max_shell_log_bytes": 10485760,
                "max_rotated_files": 5,
                "startup_timeout_secs": 120,
                "vram_context_reserve_bytes": 2147483648_u64
            },
            "profiles": [
                {
                    "id": "default",
                    "name": "Gemma 4 (26B)",
                    "is_default": true,
                    "processing_mode": "gpu",
                    "executable_path": "C:\\llama\\llama-server.exe",
                    "model_path": "D:\\models\\gemma.gguf",
                    "context_size": 8192,
                    "threads": null,
                    "flash_attention": true,
                    "host": "127.0.0.1",
                    "allow_network_exposure": false,
                    "port": 8080,
                    "extra_args": []
                },
                {
                    "id": "p2",
                    "name": "Gemma 4 (26B)",
                    "is_default": false,
                    "processing_mode": "gpu",
                    "executable_path": "C:\\llama\\llama-server.exe",
                    "model_path": "D:\\models\\gemma2.gguf",
                    "context_size": 4096,
                    "threads": 8,
                    "flash_attention": false,
                    "host": "127.0.0.1",
                    "allow_network_exposure": false,
                    "port": 8081,
                    "extra_args": []
                }
            ]
        });

        let (migrated, did_migrate) = migrate_config_json(v1).unwrap();
        assert!(did_migrate);
        assert_eq!(migrated["schema_version"], 2);
        assert_eq!(migrated["settings"]["schema_version"], 2);
        assert_eq!(
            migrated["settings"]["global_executable_path"],
            "C:\\llama\\llama-server.exe"
        );
        assert_eq!(
            migrated["settings"]["vram_tolerance_bytes"],
            500 * 1024 * 1024
        );
        assert_eq!(migrated["settings"]["local_api_enabled"], false);
        assert_eq!(migrated["settings"]["local_api_port"], 11440);

        assert_eq!(migrated["profiles"][0]["executable_path"], Value::Null);
        assert_eq!(migrated["profiles"][1]["executable_path"], Value::Null);
        assert_eq!(migrated["profiles"][0]["role"], "principal");
        assert_eq!(migrated["profiles"][0]["start_with_app"], false);
        assert_eq!(migrated["profiles"][0]["warmup"], true);
        assert_eq!(migrated["profiles"][0]["mmproj_cpu"], false);
        assert_eq!(migrated["profiles"][0]["jinja"], false);
        assert_eq!(migrated["profiles"][0]["slug"], "gemma-4-26b");
        assert_eq!(migrated["profiles"][1]["slug"], "gemma-4-26b-2");
    }

    #[test]
    fn migration_v1_to_v2_keeps_distinct_executables_per_profile() {
        let v1 = json!({
            "schema_version": 1,
            "settings": {
                "schema_version": 1,
                "autostart_enabled": false,
                "minimize_to_tray_on_close": true,
                "max_shell_log_bytes": 10485760,
                "max_rotated_files": 5,
                "startup_timeout_secs": 120,
                "vram_context_reserve_bytes": 2147483648_u64
            },
            "profiles": [
                {
                    "id": "default",
                    "name": "Perfil A",
                    "is_default": true,
                    "executable_path": "C:\\llama\\cuda\\llama-server.exe",
                    "model_path": "D:\\models\\a.gguf",
                    "context_size": 4096,
                    "host": "127.0.0.1",
                    "port": 8080,
                    "extra_args": []
                },
                {
                    "id": "p2",
                    "name": "Perfil B",
                    "is_default": false,
                    "executable_path": "C:\\llama\\cpu\\llama-server.exe",
                    "model_path": "D:\\models\\b.gguf",
                    "context_size": 4096,
                    "host": "127.0.0.1",
                    "port": 8081,
                    "extra_args": []
                }
            ]
        });

        let (migrated, did_migrate) = migrate_config_json(v1).unwrap();
        assert!(did_migrate);
        assert_eq!(migrated["settings"]["global_executable_path"], "");
        assert_eq!(
            migrated["profiles"][0]["executable_path"],
            "C:\\llama\\cuda\\llama-server.exe"
        );
        assert_eq!(
            migrated["profiles"][1]["executable_path"],
            "C:\\llama\\cpu\\llama-server.exe"
        );
    }

    #[test]
    fn migration_v1_to_v2_extracts_reserved_flags_and_preserves_unknown_args() {
        let v1 = json!({
            "schema_version": 1,
            "settings": { "schema_version": 1 },
            "profiles": [
                {
                    "id": "qwen",
                    "name": "Qwen 3.6 Híbrido",
                    "is_default": false,
                    "processing_mode": "gpu",
                    "executable_path": "C:\\llama\\llama-server.exe",
                    "model_path": "D:\\models\\qwen.gguf",
                    "context_size": 32768,
                    "flash_attention": false,
                    "host": "127.0.0.1",
                    "port": 8080,
                    "extra_args": [
                        "--cache-type-k", "q8_0",
                        "--cache-type-v=q8_0",
                        "-cmoe",
                        "--moe-cache-mib", "4864",
                        "--model-draft", "D:\\models\\draft.gguf",
                        "-ngld", "999",
                        "--spec-type", "draft-mtp",
                        "--spec-draft-n-max", "4",
                        "--mmproj", "D:\\models\\mmproj.gguf",
                        "--no-mmproj-offload",
                        "--parallel", "2",
                        "--fit", "on",
                        "--no-warmup",
                        "-b", "1024",
                        "-ub", "512",
                        "--reasoning-budget", "1024",
                        "--no-reasoning-preserve",
                        "--temp", "0.7",
                        "--top-p=0.95",
                        "--top-k", "40",
                        "--seed", "42",
                        "--jinja",
                        "--load-mode", "mmap",
                        "--alias", "qwen-hybrid",
                        "--repeat-penalty", "1.1",
                        "--custom-unknown"
                    ]
                }
            ]
        });

        let (migrated, did_migrate) = migrate_config_json(v1).unwrap();
        assert!(did_migrate);
        let p = &migrated["profiles"][0];
        assert_eq!(p["slug"], "qwen-3-6-hibrido");
        assert_eq!(p["processing_mode"], "hybrid");
        assert_eq!(p["moe_cache_mib"], 4864);
        assert_eq!(p["cache_type_k"], "q8_0");
        assert_eq!(p["cache_type_v"], "q8_0");
        assert_eq!(p["draft_model_path"], "D:\\models\\draft.gguf");
        assert_eq!(p["draft_ngl"], 999);
        assert_eq!(p["spec_type"], "draft-mtp");
        assert_eq!(p["spec_draft_n_max"], 4);
        assert_eq!(p["mmproj_path"], "D:\\models\\mmproj.gguf");
        assert_eq!(p["mmproj_cpu"], true);
        assert_eq!(p["parallel"], 2);
        assert_eq!(p["fit"], "on");
        assert_eq!(p["warmup"], false);
        assert_eq!(p["batch_size"], 1024);
        assert_eq!(p["ubatch_size"], 512);
        assert_eq!(p["reasoning_budget"], 1024);
        assert_eq!(p["reasoning_preserve"], false);
        assert_eq!(p["temp"], 0.7);
        assert_eq!(p["top_p"], 0.95);
        assert_eq!(p["top_k"], 40);
        assert_eq!(p["seed"], 42);
        assert_eq!(p["jinja"], true);
        assert_eq!(p["load_mode"], "mmap");
        assert_eq!(p["alias"], "qwen-hybrid");
        assert_eq!(
            p["extra_args"],
            json!(["--repeat-penalty", "1.1", "--custom-unknown"])
        );
    }

    #[test]
    fn migration_v1_to_v2_extracts_embedding_and_pooling_flags() {
        let v1 = json!({
            "schema_version": 1,
            "settings": { "schema_version": 1 },
            "profiles": [
                {
                    "id": "emb",
                    "name": "Embedding v5-nano",
                    "is_default": false,
                    "processing_mode": "gpu",
                    "executable_path": "C:\\llama\\llama-server.exe",
                    "model_path": "D:\\models\\emb.gguf",
                    "context_size": 8192,
                    "host": "127.0.0.1",
                    "port": 11437,
                    "extra_args": ["--embedding", "--pooling", "mean", "--ubatch-size", "2048", "--keep-me"]
                }
            ]
        });

        let (migrated, did_migrate) = migrate_config_json(v1).unwrap();
        assert!(did_migrate);
        let p = &migrated["profiles"][0];
        assert_eq!(p["role"], "embedding");
        assert_eq!(p["pooling"], "mean");
        assert_eq!(p["ubatch_size"], 2048);
        assert_eq!(p["extra_args"], json!(["--keep-me"]));
    }

    #[test]
    fn migration_v2_is_noop_and_v3_errors() {
        let v2 = json!({
            "schema_version": 2,
            "settings": { "schema_version": 2 },
            "profiles": []
        });
        let (_, did_migrate) = migrate_config_json(v2).unwrap();
        assert!(!did_migrate);

        let v3 = json!({
            "schema_version": 3,
            "settings": { "schema_version": 3 },
            "profiles": []
        });
        let err = migrate_config_json(v3).unwrap_err();
        assert_eq!(err.code, ApiErrorCode::StorageError);
    }
}
