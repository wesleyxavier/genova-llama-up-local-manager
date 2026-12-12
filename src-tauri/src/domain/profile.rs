use crate::domain::config::{ApiError, ApiErrorCode};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const DEFAULT_PROFILE_ID: &str = "default";

pub const RESERVED_FLAGS: &[&str] = &[
    "-m",
    "--model",
    "-c",
    "--ctx-size",
    "-t",
    "--threads",
    "-fa",
    "--flash-attn",
    "--host",
    "--port",
    "-ngl",
    "--n-gpu-layers",
    "--metrics",
    "-cmoe",
    "--cpu-moe",
    "--moe-cache-mib",
    "--model-draft",
    "-md",
    "-ngld",
    "--n-gpu-layers-draft",
    "--spec-type",
    "--spec-draft-n-max",
    "--mmproj",
    "--no-mmproj-offload",
    "--parallel",
    "-np",
    "--fit",
    "--no-warmup",
    "-b",
    "--batch-size",
    "-ub",
    "--ubatch-size",
    "--cache-type-k",
    "-ctk",
    "--cache-type-v",
    "-ctv",
    "--reasoning-budget",
    "--no-reasoning-preserve",
    "--temp",
    "--top-p",
    "--top-k",
    "--seed",
    "-s",
    "--jinja",
    "--load-mode",
    "--alias",
    "-a",
    "--embedding",
    "--embeddings",
    "--pooling",
];

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ProfileRole {
    #[default]
    Principal,
    Auxiliary,
    Embedding,
}

impl ProfileRole {
    pub fn default_port(self) -> u16 {
        match self {
            Self::Principal => 11435,
            Self::Auxiliary => 11436,
            Self::Embedding => 11437,
        }
    }

    pub fn default_start_with_app(self) -> bool {
        matches!(self, Self::Auxiliary)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ProcessingMode {
    Gpu,
    CpuOnly,
    Hybrid,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum KvCacheType {
    F16,
    Bf16,
    #[serde(rename = "q8_0")]
    Q8_0,
    #[serde(rename = "q4_0")]
    Q4_0,
}

impl KvCacheType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::F16 => "f16",
            Self::Bf16 => "bf16",
            Self::Q8_0 => "q8_0",
            Self::Q4_0 => "q4_0",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum FitMode {
    On,
    Off,
}

impl FitMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum LoadMode {
    Auto,
    Mmap,
    None,
}

impl LoadMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Mmap => "mmap",
            Self::None => "none",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum PoolingType {
    None,
    Mean,
    Cls,
    Last,
    Rank,
}

impl PoolingType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Mean => "mean",
            Self::Cls => "cls",
            Self::Last => "last",
            Self::Rank => "rank",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub is_default: bool,
    pub role: ProfileRole,
    pub start_with_app: bool,
    pub processing_mode: ProcessingMode,
    pub executable_path: Option<String>,
    pub model_path: String,
    pub alias: Option<String>,
    pub moe_cache_mib: Option<u32>,
    pub draft_model_path: Option<String>,
    pub draft_ngl: Option<u16>,
    pub spec_type: Option<String>,
    pub spec_draft_n_max: Option<u16>,
    pub mmproj_path: Option<String>,
    pub mmproj_cpu: bool,
    pub context_size: u32,
    pub parallel: Option<i16>,
    pub fit: Option<FitMode>,
    pub flash_attention: bool,
    pub warmup: bool,
    pub batch_size: Option<u32>,
    pub ubatch_size: Option<u32>,
    pub cache_type_k: Option<KvCacheType>,
    pub cache_type_v: Option<KvCacheType>,
    pub reasoning_budget: Option<i32>,
    pub reasoning_preserve: Option<bool>,
    pub temp: Option<f32>,
    pub top_p: Option<f32>,
    pub top_k: Option<u32>,
    pub threads: Option<u16>,
    pub seed: Option<i64>,
    pub jinja: bool,
    pub load_mode: Option<LoadMode>,
    pub pooling: Option<PoolingType>,
    pub host: String,
    pub allow_network_exposure: bool,
    pub port: u16,
    pub extra_args: Vec<String>,
    pub created_at_utc: String,
    pub updated_at_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProfileInput {
    #[serde(default)]
    pub slug: Option<String>,
    pub name: String,
    pub role: ProfileRole,
    pub start_with_app: bool,
    pub processing_mode: ProcessingMode,
    pub executable_path: Option<String>,
    pub model_path: String,
    pub alias: Option<String>,
    pub moe_cache_mib: Option<u32>,
    pub draft_model_path: Option<String>,
    pub draft_ngl: Option<u16>,
    pub spec_type: Option<String>,
    pub spec_draft_n_max: Option<u16>,
    pub mmproj_path: Option<String>,
    pub mmproj_cpu: bool,
    pub context_size: u32,
    pub parallel: Option<i16>,
    pub fit: Option<FitMode>,
    pub flash_attention: bool,
    pub warmup: bool,
    pub batch_size: Option<u32>,
    pub ubatch_size: Option<u32>,
    pub cache_type_k: Option<KvCacheType>,
    pub cache_type_v: Option<KvCacheType>,
    pub reasoning_budget: Option<i32>,
    pub reasoning_preserve: Option<bool>,
    pub temp: Option<f32>,
    pub top_p: Option<f32>,
    pub top_k: Option<u32>,
    pub threads: Option<u16>,
    pub seed: Option<i64>,
    pub jinja: bool,
    pub load_mode: Option<LoadMode>,
    pub pooling: Option<PoolingType>,
    pub host: String,
    pub allow_network_exposure: bool,
    pub port: u16,
    pub extra_args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommandPreview {
    pub executable: String,
    pub args: Vec<String>,
    pub display_line: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CanonicalConfigKey {
    pub role: ProfileRole,
    pub executable_path: String,
    pub model_path: String,
    pub alias: Option<String>,
    pub processing_mode: ProcessingMode,
    pub moe_cache_mib: Option<u32>,
    pub draft_model_path: Option<String>,
    pub draft_ngl: Option<u16>,
    pub spec_type: Option<String>,
    pub spec_draft_n_max: Option<u16>,
    pub mmproj_path: Option<String>,
    pub mmproj_cpu: bool,
    pub context_size: u32,
    pub parallel: Option<i16>,
    pub fit: Option<FitMode>,
    pub flash_attention: bool,
    pub warmup: bool,
    pub batch_size: Option<u32>,
    pub ubatch_size: Option<u32>,
    pub cache_type_k: Option<KvCacheType>,
    pub cache_type_v: Option<KvCacheType>,
    pub reasoning_budget: Option<i32>,
    pub reasoning_preserve: Option<bool>,
    pub temp_bits: Option<u32>,
    pub top_p_bits: Option<u32>,
    pub top_k: Option<u32>,
    pub threads: Option<u16>,
    pub seed: Option<i64>,
    pub jinja: bool,
    pub load_mode: Option<LoadMode>,
    pub pooling: Option<PoolingType>,
    pub host: String,
    pub extra_args: Vec<String>,
}

impl Profile {
    pub fn factory_default(executable_path: String, model_path: String) -> Self {
        let now = Utc::now().to_rfc3339();
        Self {
            id: DEFAULT_PROFILE_ID.to_string(),
            slug: "perfil-padrao".to_string(),
            name: "Perfil Padrão".to_string(),
            is_default: true,
            role: ProfileRole::Principal,
            start_with_app: false,
            processing_mode: ProcessingMode::Gpu,
            executable_path: trimmed_non_empty(Some(&executable_path)),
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
            host: "127.0.0.1".to_string(),
            allow_network_exposure: false,
            port: ProfileRole::Principal.default_port(),
            extra_args: Vec::new(),
            created_at_utc: now.clone(),
            updated_at_utc: now,
        }
    }

    pub fn from_input(
        id: String,
        is_default: bool,
        input: ProfileInput,
        existing_profiles: &[Profile],
    ) -> Self {
        let now = Utc::now().to_rfc3339();
        let slug = match trimmed_non_empty(input.slug.as_deref()) {
            Some(s) => s,
            None => generate_unique_slug(&input.name, Some(&id), existing_profiles),
        };
        Self {
            id,
            slug,
            name: input.name.trim().to_string(),
            is_default,
            role: input.role,
            start_with_app: input.start_with_app,
            processing_mode: input.processing_mode,
            executable_path: trimmed_non_empty(input.executable_path.as_deref()),
            model_path: input.model_path.trim().to_string(),
            alias: trimmed_non_empty(input.alias.as_deref()),
            moe_cache_mib: input.moe_cache_mib,
            draft_model_path: trimmed_non_empty(input.draft_model_path.as_deref()),
            draft_ngl: input.draft_ngl,
            spec_type: trimmed_non_empty(input.spec_type.as_deref()),
            spec_draft_n_max: input.spec_draft_n_max,
            mmproj_path: trimmed_non_empty(input.mmproj_path.as_deref()),
            mmproj_cpu: input.mmproj_cpu,
            context_size: input.context_size,
            parallel: input.parallel,
            fit: input.fit,
            flash_attention: input.flash_attention,
            warmup: input.warmup,
            batch_size: input.batch_size,
            ubatch_size: input.ubatch_size,
            cache_type_k: input.cache_type_k,
            cache_type_v: input.cache_type_v,
            reasoning_budget: input.reasoning_budget,
            reasoning_preserve: input.reasoning_preserve,
            temp: input.temp,
            top_p: input.top_p,
            top_k: input.top_k,
            threads: input.threads,
            seed: input.seed,
            jinja: input.jinja,
            load_mode: input.load_mode,
            pooling: input.pooling,
            host: input.host.trim().to_string(),
            allow_network_exposure: input.allow_network_exposure,
            port: input.port,
            extra_args: input.extra_args,
            created_at_utc: now.clone(),
            updated_at_utc: now,
        }
    }

    pub fn restore_factory_defaults(&mut self) {
        self.role = ProfileRole::Principal;
        self.start_with_app = false;
        self.processing_mode = ProcessingMode::Gpu;
        self.alias = None;
        self.moe_cache_mib = None;
        self.draft_model_path = None;
        self.draft_ngl = None;
        self.spec_type = None;
        self.spec_draft_n_max = None;
        self.mmproj_path = None;
        self.mmproj_cpu = false;
        self.context_size = 4096;
        self.parallel = None;
        self.fit = None;
        self.flash_attention = false;
        self.warmup = true;
        self.batch_size = None;
        self.ubatch_size = None;
        self.cache_type_k = None;
        self.cache_type_v = None;
        self.reasoning_budget = None;
        self.reasoning_preserve = None;
        self.temp = None;
        self.top_p = None;
        self.top_k = None;
        self.threads = None;
        self.seed = None;
        self.jinja = false;
        self.load_mode = None;
        self.pooling = None;
        self.host = "127.0.0.1".to_string();
        self.allow_network_exposure = false;
        self.port = ProfileRole::Principal.default_port();
        self.extra_args.clear();
        self.updated_at_utc = Utc::now().to_rfc3339();
    }

    pub fn resolve_executable_path(&self, global_executable_path: &str) -> String {
        trimmed_non_empty(self.executable_path.as_deref())
            .unwrap_or_else(|| global_executable_path.trim().to_string())
    }

    pub fn validate_fields(&self, existing_profiles: &[Profile]) -> Result<(), ApiError> {
        let trimmed_name = self.name.trim();
        if trimmed_name.is_empty() || trimmed_name.chars().count() > 64 {
            return Err(ApiError::validation(
                "name",
                "O nome do perfil deve ter entre 1 e 64 caracteres.",
            ));
        }
        let duplicate_name = existing_profiles.iter().any(|other| {
            other.id != self.id && other.name.trim().eq_ignore_ascii_case(trimmed_name)
        });
        if duplicate_name {
            return Err(ApiError {
                code: ApiErrorCode::DuplicateProfileName,
                field: Some("name".into()),
                message: format!("Já existe um perfil com o nome '{trimmed_name}'."),
                details: None,
            });
        }

        if !is_valid_slug(&self.slug) {
            return Err(ApiError::validation(
                "slug",
                "O slug deve conter de 1 a 64 caracteres [a-z0-9-].",
            ));
        }
        if existing_profiles
            .iter()
            .any(|other| other.id != self.id && other.slug == self.slug)
        {
            return Err(ApiError::validation(
                "slug",
                format!("Já existe um perfil com o slug '{}'.", self.slug),
            ));
        }

        if let Some(alias) = trimmed_non_empty(self.alias.as_deref()) {
            if alias.chars().count() > 128 {
                return Err(ApiError::validation(
                    "alias",
                    "O alias (--alias) deve ter no máximo 128 caracteres.",
                ));
            }
        }

        if self.processing_mode == ProcessingMode::Hybrid {
            match self.moe_cache_mib {
                Some(mib) if mib >= 256 => {}
                _ => {
                    return Err(ApiError::validation(
                        "moe_cache_mib",
                        "No modo Híbrido, o cache MoE (--moe-cache-mib) deve ser de pelo menos 256 MiB.",
                    ));
                }
            }
        }

        if let Some(n_max) = self.spec_draft_n_max {
            if !(1..=64).contains(&n_max) {
                return Err(ApiError::validation(
                    "spec_draft_n_max",
                    "O máximo de tokens draft (--spec-draft-n-max) deve estar entre 1 e 64.",
                ));
            }
        }

        if self.context_size < 128 {
            return Err(ApiError::validation(
                "context_size",
                "O tamanho de contexto (-c) deve ser de pelo menos 128 tokens.",
            ));
        }

        if let Some(parallel) = self.parallel {
            if parallel != -1 && !(1..=64).contains(&parallel) {
                return Err(ApiError::validation(
                    "parallel",
                    "O número de slots (--parallel) deve ser -1 ou estar entre 1 e 64.",
                ));
            }
        }

        if let Some(batch) = self.batch_size {
            if !(1..=65536).contains(&batch) {
                return Err(ApiError::validation(
                    "batch_size",
                    "O tamanho de batch (-b) deve estar entre 1 e 65536.",
                ));
            }
        }

        if let Some(ubatch) = self.ubatch_size {
            if !(1..=65536).contains(&ubatch) {
                return Err(ApiError::validation(
                    "ubatch_size",
                    "O tamanho de micro-batch (-ub) deve estar entre 1 e 65536.",
                ));
            }
        }

        if let Some(rb) = self.reasoning_budget {
            if rb < -1 {
                return Err(ApiError::validation(
                    "reasoning_budget",
                    "O orçamento de raciocínio (--reasoning-budget) deve ser -1, 0 ou >= 1.",
                ));
            }
        }

        if let Some(temp) = self.temp {
            if !temp.is_finite() || !(0.0..=2.0).contains(&temp) {
                return Err(ApiError::validation(
                    "temp",
                    "A temperatura (--temp) deve estar entre 0.0 e 2.0.",
                ));
            }
        }

        if let Some(top_p) = self.top_p {
            if !top_p.is_finite() || !(0.0..=1.0).contains(&top_p) {
                return Err(ApiError::validation(
                    "top_p",
                    "O parâmetro top-p (--top-p) deve estar entre 0.0 e 1.0.",
                ));
            }
        }

        if let Some(top_k) = self.top_k {
            if top_k > 1000 {
                return Err(ApiError::validation(
                    "top_k",
                    "O parâmetro top-k (--top-k) deve estar entre 0 e 1000.",
                ));
            }
        }

        if let Some(t) = self.threads {
            if !(1..=256).contains(&t) {
                return Err(ApiError::validation(
                    "threads",
                    "O número de threads (-t) deve estar entre 1 e 256.",
                ));
            }
        }

        if self.role != ProfileRole::Embedding && self.pooling.is_some() {
            return Err(ApiError::validation(
                "pooling",
                "O parâmetro --pooling é exclusivo para perfis com função Embedding.",
            ));
        }

        if self.port < 1024 {
            return Err(ApiError::validation(
                "port",
                "A porta deve estar entre 1024 e 65535.",
            ));
        }

        let host_norm = self.host.trim().to_ascii_lowercase();
        if host_norm.is_empty() {
            return Err(ApiError::validation(
                "host",
                "O endereço de host (--host) é obrigatório.",
            ));
        }
        let is_loopback =
            host_norm == "127.0.0.1" || host_norm == "localhost" || host_norm == "::1";
        if !is_loopback && !self.allow_network_exposure {
            return Err(ApiError::validation(
                "allow_network_exposure",
                "Expor o servidor fora de 127.0.0.1 requer confirmação explícita de segurança.",
            ));
        }

        for arg in &self.extra_args {
            let token = arg.trim();
            if token.is_empty() {
                continue;
            }
            let flag_name = token.split('=').next().unwrap_or(token);
            if RESERVED_FLAGS
                .iter()
                .any(|reserved| flag_name.eq_ignore_ascii_case(reserved))
            {
                return Err(ApiError::validation(
                    "extra_args",
                    format!(
                        "O argumento '{flag_name}' é controlado pelos campos dedicados do perfil."
                    ),
                ));
            }
        }

        Ok(())
    }

    pub fn validate_for_activation(
        &self,
        existing_profiles: &[Profile],
        global_executable_path: &str,
    ) -> Result<u64, ApiError> {
        self.validate_fields(existing_profiles)?;

        let exe_path = self.resolve_executable_path(global_executable_path);
        if exe_path.is_empty() {
            return Err(ApiError {
                code: ApiErrorCode::FileNotFound,
                field: Some("executable_path".into()),
                message: "Selecione o executável llama-server.exe antes de ativar.".into(),
                details: None,
            });
        }
        let exe = Path::new(&exe_path);
        if !exe.is_file() {
            return Err(ApiError {
                code: ApiErrorCode::FileNotFound,
                field: Some("executable_path".into()),
                message: format!("Executável não encontrado: {exe_path}"),
                details: None,
            });
        }

        if self.model_path.trim().is_empty() {
            return Err(ApiError {
                code: ApiErrorCode::FileNotFound,
                field: Some("model_path".into()),
                message: "Selecione o arquivo de modelo .gguf antes de ativar.".into(),
                details: None,
            });
        }
        let model = Path::new(self.model_path.trim());
        if !model.is_file() {
            return Err(ApiError {
                code: ApiErrorCode::FileNotFound,
                field: Some("model_path".into()),
                message: format!("Modelo .gguf não encontrado: {}", self.model_path),
                details: None,
            });
        }

        if self.role != ProfileRole::Embedding {
            if let Some(draft_path) = trimmed_non_empty(self.draft_model_path.as_deref()) {
                if !Path::new(&draft_path).is_file() {
                    return Err(ApiError {
                        code: ApiErrorCode::FileNotFound,
                        field: Some("draft_model_path".into()),
                        message: format!("Modelo draft .gguf não encontrado: {draft_path}"),
                        details: None,
                    });
                }
            }
        }

        if let Some(mmproj_path) = trimmed_non_empty(self.mmproj_path.as_deref()) {
            if !Path::new(&mmproj_path).is_file() {
                return Err(ApiError {
                    code: ApiErrorCode::FileNotFound,
                    field: Some("mmproj_path".into()),
                    message: format!("Projetor mmproj .gguf não encontrado: {mmproj_path}"),
                    details: None,
                });
            }
        }

        let meta = std::fs::metadata(model).map_err(|e| {
            ApiError::new(
                ApiErrorCode::StorageError,
                format!("Falha ao ler tamanho do modelo: {e}"),
            )
        })?;
        Ok(meta.len())
    }

    pub fn build_command_args(&self) -> Vec<String> {
        let mut args = vec!["-m".to_string(), self.model_path.trim().to_string()];

        if let Some(alias) = trimmed_non_empty(self.alias.as_deref()) {
            args.push("--alias".to_string());
            args.push(alias);
        }

        args.push("-c".to_string());
        args.push(self.context_size.to_string());
        args.push("-ngl".to_string());
        args.push(match self.processing_mode {
            ProcessingMode::Gpu | ProcessingMode::Hybrid => "999".to_string(),
            ProcessingMode::CpuOnly => "0".to_string(),
        });

        if self.processing_mode == ProcessingMode::Hybrid {
            args.push("-cmoe".to_string());
            if let Some(moe_cache) = self.moe_cache_mib {
                args.push("--moe-cache-mib".to_string());
                args.push(moe_cache.to_string());
            }
        }

        if self.role == ProfileRole::Embedding {
            args.push("--embedding".to_string());
            if let Some(pooling) = self.pooling {
                args.push("--pooling".to_string());
                args.push(pooling.as_str().to_string());
            }
        } else {
            if let Some(draft_model) = trimmed_non_empty(self.draft_model_path.as_deref()) {
                args.push("--model-draft".to_string());
                args.push(draft_model);
                let effective_draft_ngl =
                    self.draft_ngl
                        .or(if self.processing_mode != ProcessingMode::CpuOnly {
                            Some(999)
                        } else {
                            None
                        });
                if let Some(ngld) = effective_draft_ngl {
                    args.push("-ngld".to_string());
                    args.push(ngld.to_string());
                }
            }
            if let Some(spec_type) = trimmed_non_empty(self.spec_type.as_deref()) {
                args.push("--spec-type".to_string());
                args.push(spec_type);
            }
            if let Some(n_max) = self.spec_draft_n_max {
                args.push("--spec-draft-n-max".to_string());
                args.push(n_max.to_string());
            }
        }

        if let Some(mmproj) = trimmed_non_empty(self.mmproj_path.as_deref()) {
            args.push("--mmproj".to_string());
            args.push(mmproj);
            if self.mmproj_cpu {
                args.push("--no-mmproj-offload".to_string());
            }
        }

        if let Some(parallel) = self.parallel {
            args.push("--parallel".to_string());
            args.push(parallel.to_string());
        }
        if let Some(fit) = self.fit {
            args.push("--fit".to_string());
            args.push(fit.as_str().to_string());
        }
        if self.flash_attention {
            args.push("-fa".to_string());
            args.push("on".to_string());
        }
        if !self.warmup {
            args.push("--no-warmup".to_string());
        }
        if let Some(batch) = self.batch_size {
            args.push("-b".to_string());
            args.push(batch.to_string());
        }
        if let Some(ubatch) = self.ubatch_size {
            args.push("-ub".to_string());
            args.push(ubatch.to_string());
        }
        if let Some(k) = self.cache_type_k {
            args.push("--cache-type-k".to_string());
            args.push(k.as_str().to_string());
        }
        if let Some(v) = self.cache_type_v {
            args.push("--cache-type-v".to_string());
            args.push(v.as_str().to_string());
        }

        if self.role != ProfileRole::Embedding {
            if let Some(rb) = self.reasoning_budget {
                args.push("--reasoning-budget".to_string());
                args.push(rb.to_string());
            }
            if self.reasoning_preserve == Some(false) {
                args.push("--no-reasoning-preserve".to_string());
            }
            if let Some(temp) = self.temp {
                args.push("--temp".to_string());
                args.push(temp.to_string());
            }
            if let Some(top_p) = self.top_p {
                args.push("--top-p".to_string());
                args.push(top_p.to_string());
            }
            if let Some(top_k) = self.top_k {
                args.push("--top-k".to_string());
                args.push(top_k.to_string());
            }
            if let Some(seed) = self.seed {
                args.push("--seed".to_string());
                args.push(seed.to_string());
            }
            if self.jinja {
                args.push("--jinja".to_string());
            }
        }

        if let Some(t) = self.threads {
            args.push("-t".to_string());
            args.push(t.to_string());
        }
        if let Some(load_mode) = self.load_mode {
            args.push("--load-mode".to_string());
            args.push(load_mode.as_str().to_string());
        }

        args.push("--host".to_string());
        args.push(self.host.trim().to_string());
        args.push("--port".to_string());
        args.push(self.port.to_string());
        args.push("--metrics".to_string());

        for extra in &self.extra_args {
            let trimmed = extra.trim();
            if !trimmed.is_empty() {
                args.push(trimmed.to_string());
            }
        }

        args
    }

    pub fn build_command_preview(&self, global_executable_path: &str) -> CommandPreview {
        let args = self.build_command_args();
        let exe = self.resolve_executable_path(global_executable_path);
        let display_line = std::iter::once(quote_for_display(&exe))
            .chain(args.iter().map(|a| quote_for_display(a)))
            .collect::<Vec<_>>()
            .join(" ");

        CommandPreview {
            executable: exe,
            args,
            display_line,
        }
    }

    pub fn canonical_config_key(&self) -> CanonicalConfigKey {
        self.canonical_config_key_with_global("")
    }

    pub fn canonical_config_key_with_global(
        &self,
        global_executable_path: &str,
    ) -> CanonicalConfigKey {
        CanonicalConfigKey {
            role: self.role,
            executable_path: normalize_path(&self.resolve_executable_path(global_executable_path)),
            model_path: normalize_path(&self.model_path),
            alias: trimmed_non_empty(self.alias.as_deref()),
            processing_mode: self.processing_mode,
            moe_cache_mib: self.moe_cache_mib,
            draft_model_path: trimmed_non_empty(self.draft_model_path.as_deref())
                .map(|p| normalize_path(&p)),
            draft_ngl: self.draft_ngl,
            spec_type: trimmed_non_empty(self.spec_type.as_deref()),
            spec_draft_n_max: self.spec_draft_n_max,
            mmproj_path: trimmed_non_empty(self.mmproj_path.as_deref()).map(|p| normalize_path(&p)),
            mmproj_cpu: self.mmproj_cpu,
            context_size: self.context_size,
            parallel: self.parallel,
            fit: self.fit,
            flash_attention: self.flash_attention,
            warmup: self.warmup,
            batch_size: self.batch_size,
            ubatch_size: self.ubatch_size,
            cache_type_k: self.cache_type_k,
            cache_type_v: self.cache_type_v,
            reasoning_budget: self.reasoning_budget,
            reasoning_preserve: self.reasoning_preserve,
            temp_bits: normalize_f32_bits(self.temp),
            top_p_bits: normalize_f32_bits(self.top_p),
            top_k: self.top_k,
            threads: self.threads,
            seed: self.seed,
            jinja: self.jinja,
            load_mode: self.load_mode,
            pooling: self.pooling,
            host: normalize_host(&self.host),
            extra_args: self
                .extra_args
                .iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
        }
    }
}

pub fn slugify(raw: &str) -> String {
    let mut out = String::with_capacity(64);
    let mut prev_dash = true;
    for ch in raw.chars() {
        let mapped = match ch {
            'a'..='z' | '0'..='9' => Some(ch),
            'A'..='Z' => Some(ch.to_ascii_lowercase()),
            'á' | 'à' | 'ã' | 'â' | 'ä' | 'Á' | 'À' | 'Ã' | 'Â' | 'Ä' => Some('a'),
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => Some('e'),
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => Some('i'),
            'ó' | 'ò' | 'õ' | 'ô' | 'ö' | 'Ó' | 'Ò' | 'Õ' | 'Ô' | 'Ö' => Some('o'),
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => Some('u'),
            'ç' | 'Ç' => Some('c'),
            'ñ' | 'Ñ' => Some('n'),
            _ => None,
        };
        match mapped {
            Some(c) => {
                if out.len() >= 64 {
                    break;
                }
                out.push(c);
                prev_dash = false;
            }
            None => {
                if !prev_dash && out.len() < 64 {
                    out.push('-');
                    prev_dash = true;
                }
            }
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "perfil".to_string()
    } else {
        trimmed
    }
}

pub fn generate_unique_slug(
    raw: &str,
    self_id: Option<&str>,
    existing_profiles: &[Profile],
) -> String {
    let base = slugify(raw);
    let collides = |candidate: &str| {
        existing_profiles
            .iter()
            .any(|other| self_id.is_none_or(|id| other.id != id) && other.slug == candidate)
    };
    if !collides(&base) {
        return base;
    }
    let mut suffix = 2usize;
    loop {
        let suffix_str = format!("-{suffix}");
        let max_base_len = 64usize.saturating_sub(suffix_str.len());
        let prefix = base[..base.len().min(max_base_len)].trim_end_matches('-');
        let prefix = if prefix.is_empty() { "perfil" } else { prefix };
        let candidate = format!("{prefix}{suffix_str}");
        if !collides(&candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

fn is_valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 64
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn trimmed_non_empty(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn normalize_f32_bits(val: Option<f32>) -> Option<u32> {
    val.map(|v| {
        if v == 0.0 {
            0.0f32.to_bits()
        } else {
            v.to_bits()
        }
    })
}

fn normalize_path(raw: &str) -> String {
    let trimmed = raw.trim();
    std::fs::canonicalize(trimmed)
        .map(|p| p.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_else(|_| trimmed.replace('/', "\\").to_ascii_lowercase())
}

fn normalize_host(raw: &str) -> String {
    let h = raw.trim().to_ascii_lowercase();
    if h == "localhost" {
        "127.0.0.1".to_string()
    } else {
        h
    }
}

fn quote_for_display(token: &str) -> String {
    if token.contains(' ') {
        format!("\"{token}\"")
    } else {
        token.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[test]
    fn factory_default_has_expected_values_and_restore_preserves_paths() {
        let mut p = Profile::factory_default(
            "C:\\ai\\llama-server.exe".into(),
            "D:\\models\\chat.gguf".into(),
        );
        assert_eq!(p.id, DEFAULT_PROFILE_ID);
        assert_eq!(p.slug, "perfil-padrao");
        assert!(p.is_default);
        assert_eq!(p.role, ProfileRole::Principal);
        assert!(!p.start_with_app);
        assert_eq!(p.processing_mode, ProcessingMode::Gpu);
        assert_eq!(p.context_size, 4096);
        assert!(p.warmup);
        assert_eq!(p.host, "127.0.0.1");
        assert_eq!(p.port, 11435);

        p.role = ProfileRole::Auxiliary;
        p.start_with_app = true;
        p.processing_mode = ProcessingMode::CpuOnly;
        p.context_size = 16384;
        p.threads = Some(12);
        p.flash_attention = true;
        p.warmup = false;
        p.port = 8099;
        p.extra_args = vec!["--embedding".into()];

        p.restore_factory_defaults();
        assert_eq!(p.role, ProfileRole::Principal);
        assert!(!p.start_with_app);
        assert_eq!(p.processing_mode, ProcessingMode::Gpu);
        assert_eq!(p.context_size, 4096);
        assert_eq!(p.threads, None);
        assert!(!p.flash_attention);
        assert!(p.warmup);
        assert_eq!(p.port, 11435);
        assert!(p.extra_args.is_empty());
        assert_eq!(
            p.executable_path.as_deref(),
            Some("C:\\ai\\llama-server.exe")
        );
        assert_eq!(p.model_path, "D:\\models\\chat.gguf");
    }

    #[test]
    fn command_builder_maps_gpu_to_999_and_cpu_only_to_0() {
        let mut p = Profile::factory_default("C:\\llama-server.exe".into(), "D:\\a b.gguf".into());
        p.threads = Some(8);
        p.flash_attention = true;
        let gpu_preview = p.build_command_preview("");
        assert_eq!(
            gpu_preview.args,
            vec![
                "-m",
                "D:\\a b.gguf",
                "-c",
                "4096",
                "-ngl",
                "999",
                "-fa",
                "on",
                "-t",
                "8",
                "--host",
                "127.0.0.1",
                "--port",
                "11435",
                "--metrics",
            ]
        );
        assert!(gpu_preview.display_line.contains("\"D:\\a b.gguf\""));

        p.processing_mode = ProcessingMode::CpuOnly;
        let cpu_preview = p.build_command_preview("");
        let ngl_idx = cpu_preview.args.iter().position(|a| a == "-ngl").unwrap();
        assert_eq!(cpu_preview.args[ngl_idx + 1], "0");
    }

    #[test]
    fn validation_rejects_reserved_flags_partial_ngl_and_unconfirmed_external_host() {
        let mut p = Profile::factory_default("exe".into(), "model".into());

        p.extra_args = vec!["-ngl".into(), "28".into()];
        let err = p.validate_fields(&[]).unwrap_err();
        assert_eq!(err.field.as_deref(), Some("extra_args"));

        p.extra_args = vec!["--threads=4".into()];
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("extra_args")
        );

        p.extra_args.clear();
        p.host = "0.0.0.0".into();
        let host_err = p.validate_fields(&[]).unwrap_err();
        assert_eq!(host_err.field.as_deref(), Some("allow_network_exposure"));

        p.allow_network_exposure = true;
        assert!(p.validate_fields(&[]).is_ok());
    }

    #[test]
    fn validation_rejects_duplicate_names_invalid_ports_and_missing_files() {
        let existing = vec![Profile::factory_default("a".into(), "b".into())];
        let mut custom = Profile::factory_default("a".into(), "b".into());
        custom.id = "custom-1".into();
        custom.slug = "custom-1".into();
        custom.is_default = false;
        custom.name = "perfil padrão".into();
        assert_eq!(
            custom.validate_fields(&existing).unwrap_err().code,
            ApiErrorCode::DuplicateProfileName
        );

        custom.name = "Custom".into();
        custom.port = 80;
        assert_eq!(
            custom
                .validate_fields(&existing)
                .unwrap_err()
                .field
                .as_deref(),
            Some("port")
        );

        custom.port = 8081;
        let missing = custom.validate_for_activation(&existing, "").unwrap_err();
        assert_eq!(missing.code, ApiErrorCode::FileNotFound);
    }

    #[test]
    fn activation_validation_returns_model_size_when_files_exist() {
        let exe = NamedTempFile::new().unwrap();
        let model = NamedTempFile::new().unwrap();
        std::fs::write(model.path(), vec![0u8; 4096]).unwrap();

        let p = Profile::factory_default(
            exe.path().to_string_lossy().into_owned(),
            model.path().to_string_lossy().into_owned(),
        );
        let size = p.validate_for_activation(&[], "").unwrap();
        assert_eq!(size, 4096);
    }

    #[test]
    fn canonical_config_key_ignores_id_name_and_port() {
        let p1 = Profile::factory_default("C:\\llama.exe".into(), "D:\\m.gguf".into());
        let mut p2 = p1.clone();
        p2.id = "other-id".into();
        p2.name = "Clone".into();
        p2.port = 8081;
        assert_eq!(p1.canonical_config_key(), p2.canonical_config_key());

        p2.context_size = 8192;
        assert_ne!(p1.canonical_config_key(), p2.canonical_config_key());
    }

    #[test]
    fn role_defaults_and_pooling_validation_follow_v2_spec() {
        assert_eq!(ProfileRole::Principal.default_port(), 11435);
        assert_eq!(ProfileRole::Auxiliary.default_port(), 11436);
        assert_eq!(ProfileRole::Embedding.default_port(), 11437);
        assert!(!ProfileRole::Principal.default_start_with_app());
        assert!(ProfileRole::Auxiliary.default_start_with_app());
        assert!(!ProfileRole::Embedding.default_start_with_app());

        let mut p = Profile::factory_default("C:\\llama.exe".into(), "D:\\m.gguf".into());
        p.role = ProfileRole::Principal;
        p.pooling = Some(PoolingType::Mean);
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("pooling")
        );

        p.role = ProfileRole::Embedding;
        p.port = 11437;
        assert!(p.validate_fields(&[]).is_ok());
    }

    #[test]
    fn slug_generation_and_validation_enforce_format_and_uniqueness() {
        assert_eq!(slugify("Perfil Padrão"), "perfil-padrao");
        assert_eq!(slugify("Qwen 3.6 35B Híbrido"), "qwen-3-6-35b-hibrido");
        assert_eq!(slugify("   "), "perfil");

        let mut p1 = Profile::factory_default("exe".into(), "m".into());
        p1.id = "p1".into();
        p1.is_default = false;
        p1.name = "Julia-1 BF16".into();
        p1.slug = generate_unique_slug(&p1.name, None, &[]);
        assert_eq!(p1.slug, "julia-1-bf16");

        let dup_slug = generate_unique_slug("Julia-1 BF16", None, std::slice::from_ref(&p1));
        assert_eq!(dup_slug, "julia-1-bf16-2");

        let mut invalid = p1.clone();
        invalid.id = "p2".into();
        invalid.name = "Outra".into();
        invalid.slug = "INVALID_SLUG!".into();
        assert_eq!(
            invalid
                .validate_fields(&[p1.clone()])
                .unwrap_err()
                .field
                .as_deref(),
            Some("slug")
        );

        invalid.slug = p1.slug.clone();
        assert_eq!(
            invalid.validate_fields(&[p1]).unwrap_err().field.as_deref(),
            Some("slug")
        );
    }

    #[test]
    fn validation_enforces_hybrid_moe_and_v2_field_bounds() {
        let mut p = Profile::factory_default("exe".into(), "model".into());

        p.processing_mode = ProcessingMode::Hybrid;
        p.moe_cache_mib = None;
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("moe_cache_mib")
        );
        p.moe_cache_mib = Some(128);
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("moe_cache_mib")
        );
        p.moe_cache_mib = Some(4864);
        assert!(p.validate_fields(&[]).is_ok());

        p.context_size = 127;
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("context_size")
        );
        p.context_size = 128;

        p.spec_draft_n_max = Some(0);
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("spec_draft_n_max")
        );
        p.spec_draft_n_max = Some(65);
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("spec_draft_n_max")
        );
        p.spec_draft_n_max = Some(6);

        p.parallel = Some(0);
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("parallel")
        );
        p.parallel = Some(-1);
        assert!(p.validate_fields(&[]).is_ok());
        p.parallel = Some(65);
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("parallel")
        );
        p.parallel = Some(1);

        p.batch_size = Some(0);
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("batch_size")
        );
        p.batch_size = Some(512);

        p.ubatch_size = Some(65537);
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("ubatch_size")
        );
        p.ubatch_size = Some(512);

        p.reasoning_budget = Some(-2);
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("reasoning_budget")
        );
        p.reasoning_budget = Some(-1);

        p.temp = Some(2.5);
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("temp")
        );
        p.temp = Some(0.2);

        p.top_p = Some(1.1);
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("top_p")
        );
        p.top_p = Some(0.95);

        p.top_k = Some(1001);
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("top_k")
        );
        p.top_k = Some(40);

        p.threads = Some(257);
        assert_eq!(
            p.validate_fields(&[]).unwrap_err().field.as_deref(),
            Some("threads")
        );
        p.threads = Some(8);

        assert!(p.validate_fields(&[]).is_ok());
    }

    #[test]
    fn validation_rejects_all_v2_reserved_flags_in_extra_args() {
        let mut p = Profile::factory_default("exe".into(), "model".into());
        for flag in RESERVED_FLAGS {
            p.extra_args = vec![(*flag).to_string()];
            let err = p.validate_fields(&[]).unwrap_err();
            assert_eq!(
                err.field.as_deref(),
                Some("extra_args"),
                "expected reserved flag {flag} to be rejected"
            );
        }
    }

    #[test]
    fn activation_validation_supports_global_executable_fallback_and_checks_draft_and_mmproj() {
        let global_exe = NamedTempFile::new().unwrap();
        let model = NamedTempFile::new().unwrap();
        let draft = NamedTempFile::new().unwrap();
        let mmproj = NamedTempFile::new().unwrap();
        std::fs::write(model.path(), vec![0u8; 2048]).unwrap();

        let mut p =
            Profile::factory_default(String::new(), model.path().to_string_lossy().into_owned());
        p.executable_path = None;
        let global_path = global_exe.path().to_string_lossy().into_owned();

        assert_eq!(
            p.validate_for_activation(&[], "")
                .unwrap_err()
                .field
                .as_deref(),
            Some("executable_path")
        );
        assert_eq!(p.validate_for_activation(&[], &global_path).unwrap(), 2048);

        p.draft_model_path = Some("Z:\\nonexistent\\draft.gguf".into());
        let draft_err = p.validate_for_activation(&[], &global_path).unwrap_err();
        assert_eq!(draft_err.code, ApiErrorCode::FileNotFound);
        assert_eq!(draft_err.field.as_deref(), Some("draft_model_path"));

        p.draft_model_path = Some(draft.path().to_string_lossy().into_owned());
        p.mmproj_path = Some("Z:\\nonexistent\\mmproj.gguf".into());
        let mmproj_err = p.validate_for_activation(&[], &global_path).unwrap_err();
        assert_eq!(mmproj_err.code, ApiErrorCode::FileNotFound);
        assert_eq!(mmproj_err.field.as_deref(), Some("mmproj_path"));

        p.mmproj_path = Some(mmproj.path().to_string_lossy().into_owned());
        assert_eq!(p.validate_for_activation(&[], &global_path).unwrap(), 2048);
    }

    #[test]
    fn command_args_match_gemma_4_mtp_reference_profile() {
        let mut p = Profile::factory_default(String::new(), "C:\\Models\\gemma-4-12b.gguf".into());
        p.role = ProfileRole::Principal;
        p.processing_mode = ProcessingMode::Gpu;
        p.alias = Some("Gemma-4-12b-it".into());
        p.context_size = 131072;
        p.draft_model_path = Some("C:\\Models\\gemma-4-mtp.gguf".into());
        p.draft_ngl = None;
        p.spec_type = Some("draft-mtp".into());
        p.spec_draft_n_max = Some(4);
        p.mmproj_path = Some("C:\\Models\\gemma-4-mmproj.gguf".into());
        p.mmproj_cpu = false;
        p.flash_attention = true;
        p.warmup = true;
        p.cache_type_k = Some(KvCacheType::Q8_0);
        p.cache_type_v = Some(KvCacheType::Q8_0);
        p.port = 11435;

        let preview = p.build_command_preview("C:\\llama\\llama-server.exe");
        assert_eq!(preview.executable, "C:\\llama\\llama-server.exe");
        assert_eq!(
            preview.args,
            vec![
                "-m",
                "C:\\Models\\gemma-4-12b.gguf",
                "--alias",
                "Gemma-4-12b-it",
                "-c",
                "131072",
                "-ngl",
                "999",
                "--model-draft",
                "C:\\Models\\gemma-4-mtp.gguf",
                "-ngld",
                "999",
                "--spec-type",
                "draft-mtp",
                "--spec-draft-n-max",
                "4",
                "--mmproj",
                "C:\\Models\\gemma-4-mmproj.gguf",
                "-fa",
                "on",
                "--cache-type-k",
                "q8_0",
                "--cache-type-v",
                "q8_0",
                "--host",
                "127.0.0.1",
                "--port",
                "11435",
                "--metrics",
            ]
        );
    }

    #[test]
    fn command_args_match_qwen_3_6_hybrid_reference_profile() {
        let mut p = Profile::factory_default(
            "C:\\custom\\llama-server.exe".into(),
            "C:\\Models\\Qwen3.6-35B-A3B.gguf".into(),
        );
        p.role = ProfileRole::Principal;
        p.processing_mode = ProcessingMode::Hybrid;
        p.moe_cache_mib = Some(4864);
        p.alias = Some("Qwen3.6-35B-A3B-UD".into());
        p.context_size = 98304;
        p.spec_draft_n_max = Some(6);
        p.parallel = Some(1);
        p.fit = Some(FitMode::Off);
        p.flash_attention = true;
        p.warmup = true;
        p.cache_type_k = Some(KvCacheType::Q8_0);
        p.cache_type_v = Some(KvCacheType::Q4_0);
        p.reasoning_preserve = Some(false);
        p.temp = Some(0.2);
        p.port = 11435;

        let preview = p.build_command_preview("C:\\global\\llama-server.exe");
        assert_eq!(preview.executable, "C:\\custom\\llama-server.exe");
        assert_eq!(
            preview.args,
            vec![
                "-m",
                "C:\\Models\\Qwen3.6-35B-A3B.gguf",
                "--alias",
                "Qwen3.6-35B-A3B-UD",
                "-c",
                "98304",
                "-ngl",
                "999",
                "-cmoe",
                "--moe-cache-mib",
                "4864",
                "--spec-draft-n-max",
                "6",
                "--parallel",
                "1",
                "--fit",
                "off",
                "-fa",
                "on",
                "--cache-type-k",
                "q8_0",
                "--cache-type-v",
                "q4_0",
                "--no-reasoning-preserve",
                "--temp",
                "0.2",
                "--host",
                "127.0.0.1",
                "--port",
                "11435",
                "--metrics",
            ]
        );
    }

    #[test]
    fn command_args_match_julia_1_bf16_reference_profile() {
        let mut p =
            Profile::factory_default(String::new(), "C:\\LLamaModels\\Julia-1-BF16.gguf".into());
        p.role = ProfileRole::Auxiliary;
        p.start_with_app = true;
        p.processing_mode = ProcessingMode::Gpu;
        p.context_size = 4096;
        p.batch_size = Some(512);
        p.warmup = false;
        p.flash_attention = true;
        p.parallel = Some(1);
        p.port = 11436;

        assert_eq!(
            p.build_command_args(),
            vec![
                "-m",
                "C:\\LLamaModels\\Julia-1-BF16.gguf",
                "-c",
                "4096",
                "-ngl",
                "999",
                "--parallel",
                "1",
                "-fa",
                "on",
                "--no-warmup",
                "-b",
                "512",
                "--host",
                "127.0.0.1",
                "--port",
                "11436",
                "--metrics",
            ]
        );
    }

    #[test]
    fn command_args_match_embedding_v5_nano_and_omit_generation_fields() {
        let mut p = Profile::factory_default(String::new(), "C:\\Models\\v5-nano.gguf".into());
        p.role = ProfileRole::Embedding;
        p.processing_mode = ProcessingMode::CpuOnly;
        p.context_size = 8192;
        p.pooling = Some(PoolingType::Mean);
        p.batch_size = Some(2048);
        p.ubatch_size = Some(512);
        p.threads = Some(6);
        p.port = 11437;
        // Generation fields set on struct MUST be omitted for embedding role
        p.draft_model_path = Some("C:\\Models\\ignored-draft.gguf".into());
        p.spec_type = Some("draft-mtp".into());
        p.spec_draft_n_max = Some(4);
        p.reasoning_budget = Some(1024);
        p.reasoning_preserve = Some(false);
        p.temp = Some(0.7);
        p.top_p = Some(0.9);
        p.top_k = Some(40);
        p.seed = Some(42);
        p.jinja = true;

        assert_eq!(
            p.build_command_args(),
            vec![
                "-m",
                "C:\\Models\\v5-nano.gguf",
                "-c",
                "8192",
                "-ngl",
                "0",
                "--embedding",
                "--pooling",
                "mean",
                "-b",
                "2048",
                "-ub",
                "512",
                "-t",
                "6",
                "--host",
                "127.0.0.1",
                "--port",
                "11437",
                "--metrics",
            ]
        );

        p.pooling = None;
        let args_no_pooling = p.build_command_args();
        assert!(args_no_pooling.contains(&"--embedding".to_string()));
        assert!(!args_no_pooling.contains(&"--pooling".to_string()));
    }
}
