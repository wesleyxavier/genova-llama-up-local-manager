use crate::domain::config::{ApiError, ApiErrorCode};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const DEFAULT_PROFILE_ID: &str = "default";

const RESERVED_FLAGS: &[&str] = &[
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
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ProcessingMode {
    Gpu,
    CpuOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub processing_mode: ProcessingMode,
    pub executable_path: String,
    pub model_path: String,
    pub context_size: u32,
    pub threads: Option<u16>,
    pub flash_attention: bool,
    pub host: String,
    pub allow_network_exposure: bool,
    pub port: u16,
    pub extra_args: Vec<String>,
    pub created_at_utc: String,
    pub updated_at_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfileInput {
    pub name: String,
    pub processing_mode: ProcessingMode,
    pub executable_path: String,
    pub model_path: String,
    pub context_size: u32,
    pub threads: Option<u16>,
    pub flash_attention: bool,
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
    pub executable_path: String,
    pub model_path: String,
    pub processing_mode: ProcessingMode,
    pub context_size: u32,
    pub threads: Option<u16>,
    pub flash_attention: bool,
    pub host: String,
    pub extra_args: Vec<String>,
}

impl Profile {
    pub fn factory_default(executable_path: String, model_path: String) -> Self {
        let now = Utc::now().to_rfc3339();
        Self {
            id: DEFAULT_PROFILE_ID.to_string(),
            name: "Perfil Padrão".to_string(),
            is_default: true,
            processing_mode: ProcessingMode::Gpu,
            executable_path,
            model_path,
            context_size: 4096,
            threads: None,
            flash_attention: false,
            host: "127.0.0.1".to_string(),
            allow_network_exposure: false,
            port: 8080,
            extra_args: Vec::new(),
            created_at_utc: now.clone(),
            updated_at_utc: now,
        }
    }

    pub fn restore_factory_defaults(&mut self) {
        self.processing_mode = ProcessingMode::Gpu;
        self.context_size = 4096;
        self.threads = None;
        self.flash_attention = false;
        self.host = "127.0.0.1".to_string();
        self.allow_network_exposure = false;
        self.port = 8080;
        self.extra_args.clear();
        self.updated_at_utc = Utc::now().to_rfc3339();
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

        if self.context_size < 128 {
            return Err(ApiError::validation(
                "context_size",
                "O tamanho de contexto (-c) deve ser de pelo menos 128 tokens.",
            ));
        }

        if let Some(t) = self.threads {
            if t == 0 {
                return Err(ApiError::validation(
                    "threads",
                    "O número de threads (-t) deve ser maior ou igual a 1.",
                ));
            }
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
                        "O argumento '{flag_name}' é controlado pelos campos dedicados do perfil (incluindo GPU/Somente CPU sem divisão parcial)."
                    ),
                ));
            }
        }

        Ok(())
    }

    pub fn validate_for_activation(&self, existing_profiles: &[Profile]) -> Result<u64, ApiError> {
        self.validate_fields(existing_profiles)?;

        if self.executable_path.trim().is_empty() {
            return Err(ApiError {
                code: ApiErrorCode::FileNotFound,
                field: Some("executable_path".into()),
                message: "Selecione o executável llama-server.exe antes de ativar.".into(),
                details: None,
            });
        }
        let exe = Path::new(self.executable_path.trim());
        if !exe.is_file() {
            return Err(ApiError {
                code: ApiErrorCode::FileNotFound,
                field: Some("executable_path".into()),
                message: format!("Executável não encontrado: {}", self.executable_path),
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

        let meta = std::fs::metadata(model).map_err(|e| {
            ApiError::new(
                ApiErrorCode::StorageError,
                format!("Falha ao ler tamanho do modelo: {e}"),
            )
        })?;
        Ok(meta.len())
    }

    pub fn build_command_preview(&self) -> CommandPreview {
        let mut args = vec![
            "-m".to_string(),
            self.model_path.trim().to_string(),
            "-c".to_string(),
            self.context_size.to_string(),
            "-ngl".to_string(),
            match self.processing_mode {
                ProcessingMode::Gpu => "999".to_string(),
                ProcessingMode::CpuOnly => "0".to_string(),
            },
        ];

        if let Some(t) = self.threads {
            args.push("-t".to_string());
            args.push(t.to_string());
        }
        if self.flash_attention {
            args.push("--flash-attn".to_string());
            args.push("on".to_string());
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

        let exe = self.executable_path.trim().to_string();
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
        CanonicalConfigKey {
            executable_path: normalize_path(&self.executable_path),
            model_path: normalize_path(&self.model_path),
            processing_mode: self.processing_mode,
            context_size: self.context_size,
            threads: self.threads,
            flash_attention: self.flash_attention,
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
        assert!(p.is_default);
        assert_eq!(p.processing_mode, ProcessingMode::Gpu);
        assert_eq!(p.context_size, 4096);
        assert_eq!(p.host, "127.0.0.1");
        assert_eq!(p.port, 8080);

        p.processing_mode = ProcessingMode::CpuOnly;
        p.context_size = 16384;
        p.threads = Some(12);
        p.flash_attention = true;
        p.port = 8099;
        p.extra_args = vec!["--embedding".into()];

        p.restore_factory_defaults();
        assert_eq!(p.processing_mode, ProcessingMode::Gpu);
        assert_eq!(p.context_size, 4096);
        assert_eq!(p.threads, None);
        assert!(!p.flash_attention);
        assert_eq!(p.port, 8080);
        assert!(p.extra_args.is_empty());
        assert_eq!(p.executable_path, "C:\\ai\\llama-server.exe");
        assert_eq!(p.model_path, "D:\\models\\chat.gguf");
    }

    #[test]
    fn command_builder_maps_gpu_to_999_and_cpu_only_to_0() {
        let mut p = Profile::factory_default("C:\\llama-server.exe".into(), "D:\\a b.gguf".into());
        p.threads = Some(8);
        p.flash_attention = true;
        let gpu_preview = p.build_command_preview();
        assert_eq!(
            gpu_preview.args,
            vec![
                "-m",
                "D:\\a b.gguf",
                "-c",
                "4096",
                "-ngl",
                "999",
                "-t",
                "8",
                "--flash-attn",
                "on",
                "--host",
                "127.0.0.1",
                "--port",
                "8080",
                "--metrics",
            ]
        );
        assert!(gpu_preview.display_line.contains("\"D:\\a b.gguf\""));

        p.processing_mode = ProcessingMode::CpuOnly;
        let cpu_preview = p.build_command_preview();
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
        let missing = custom.validate_for_activation(&existing).unwrap_err();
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
        let size = p.validate_for_activation(&[]).unwrap();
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
}
