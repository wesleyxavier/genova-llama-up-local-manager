use crate::domain::config::{
    migrate_config_json, ApiError, ApiErrorCode, AppSettings, CURRENT_SCHEMA_VERSION,
};
use crate::domain::log_classifier::ShellLine;
use crate::domain::profile::Profile;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PersistedConfig {
    pub schema_version: u32,
    pub settings: AppSettings,
    pub profiles: Vec<Profile>,
}

impl Default for PersistedConfig {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            settings: AppSettings::default(),
            profiles: vec![Profile::factory_default(String::new(), String::new())],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RuntimeInstanceRecord {
    pub profile_id: String,
    pub profile_name: String,
    pub pid: u32,
    pub process_creation_time: u64,
    pub port: u16,
    pub started_at_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CleanLogsResult {
    pub deleted_files: usize,
    pub freed_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct StoragePaths {
    pub base_dir: PathBuf,
    pub config_file: PathBuf,
    pub config_backup_file: PathBuf,
    pub runtime_file: PathBuf,
    pub logs_dir: PathBuf,
    pub app_log_file: PathBuf,
}

impl StoragePaths {
    pub fn resolve_default() -> Self {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("LlamaServerManager");
        Self::from_base_dir(base)
    }

    pub fn from_base_dir(base_dir: PathBuf) -> Self {
        Self {
            config_file: base_dir.join("config.json"),
            config_backup_file: base_dir.join("config.json.bak"),
            runtime_file: base_dir.join("runtime.json"),
            logs_dir: base_dir.join("logs"),
            app_log_file: base_dir.join("app.log"),
            base_dir,
        }
    }

    pub fn ensure_dirs(&self) -> Result<(), ApiError> {
        fs::create_dir_all(&self.base_dir).map_err(storage_err)?;
        fs::create_dir_all(&self.logs_dir).map_err(storage_err)?;
        Ok(())
    }

    pub fn instance_log_path(&self, profile_id: &str) -> PathBuf {
        let safe_id: String = profile_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.logs_dir.join(format!("{safe_id}.log"))
    }
}

fn storage_err(err: impl std::fmt::Display) -> ApiError {
    ApiError::new(
        ApiErrorCode::StorageError,
        format!("Erro de armazenamento local: {err}"),
    )
}

pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), ApiError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(storage_err)?;
    }
    let tmp_path = path.with_extension("tmp");
    {
        let mut f = File::create(&tmp_path).map_err(storage_err)?;
        f.write_all(bytes).map_err(storage_err)?;
        f.sync_all().map_err(storage_err)?;
    }
    if path.exists() {
        // On Windows std::fs::rename replaces existing files in modern Rust,
        // but fallback remove_file keeps behavior uniform across filesystems.
        if fs::rename(&tmp_path, path).is_err() {
            fs::remove_file(path).map_err(storage_err)?;
            fs::rename(&tmp_path, path).map_err(storage_err)?;
        }
    } else {
        fs::rename(&tmp_path, path).map_err(storage_err)?;
    }
    Ok(())
}

/// Loads `config.json`, migrating older schemas (creating `.bak` first) or falling back
/// to `.bak` if `config.json` is corrupted. Returns `(config, warning_message)`.
pub fn load_or_init_config(
    paths: &StoragePaths,
) -> Result<(PersistedConfig, Option<String>), ApiError> {
    paths.ensure_dirs()?;

    if !paths.config_file.exists() {
        if paths.config_backup_file.exists() {
            if let Ok(cfg) = read_and_migrate_file(&paths.config_backup_file, None) {
                save_config(paths, &cfg)?;
                return Ok((
                    cfg,
                    Some("Configuração restaurada a partir do backup (.bak).".to_string()),
                ));
            }
        }
        let default_cfg = PersistedConfig::default();
        save_config(paths, &default_cfg)?;
        return Ok((default_cfg, None));
    }

    match read_and_migrate_file(&paths.config_file, Some(&paths.config_backup_file)) {
        Ok(cfg) => {
            if !paths.config_backup_file.exists() {
                let _ = fs::copy(&paths.config_file, &paths.config_backup_file);
            }
            Ok((cfg, None))
        }
        Err(primary_err) => {
            if paths.config_backup_file.exists() {
                if let Ok(restored) = read_and_migrate_file(&paths.config_backup_file, None) {
                    save_config(paths, &restored)?;
                    return Ok((
                        restored,
                        Some(format!(
                            "Arquivo config.json corrompido ({}). Restaurado do último backup válido.",
                            primary_err.message
                        )),
                    ));
                }
            }
            Err(primary_err)
        }
    }
}

fn read_and_migrate_file(
    file_path: &Path,
    backup_target: Option<&Path>,
) -> Result<PersistedConfig, ApiError> {
    let raw_str = fs::read_to_string(file_path).map_err(storage_err)?;
    let raw_json: serde_json::Value = serde_json::from_str(&raw_str).map_err(storage_err)?;
    let (migrated_val, did_migrate) = migrate_config_json(raw_json)?;

    if did_migrate {
        if let Some(bak) = backup_target {
            fs::copy(file_path, bak).map_err(storage_err)?;
        }
    }

    let mut cfg: PersistedConfig = serde_json::from_value(migrated_val).map_err(storage_err)?;
    if !cfg.profiles.iter().any(|p| p.is_default) {
        cfg.profiles
            .insert(0, Profile::factory_default(String::new(), String::new()));
    }
    cfg.settings.validate()?;

    if did_migrate {
        let serialized = serde_json::to_vec_pretty(&cfg).map_err(storage_err)?;
        atomic_write_bytes(file_path, &serialized)?;
    }

    Ok(cfg)
}

pub fn save_config(paths: &StoragePaths, cfg: &PersistedConfig) -> Result<(), ApiError> {
    paths.ensure_dirs()?;
    if paths.config_file.exists() {
        let _ = fs::copy(&paths.config_file, &paths.config_backup_file);
    }
    let bytes = serde_json::to_vec_pretty(cfg).map_err(storage_err)?;
    atomic_write_bytes(&paths.config_file, &bytes)
}

pub fn load_runtime_records(paths: &StoragePaths) -> Vec<RuntimeInstanceRecord> {
    let Ok(text) = fs::read_to_string(&paths.runtime_file) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_runtime_records(
    paths: &StoragePaths,
    records: &[RuntimeInstanceRecord],
) -> Result<(), ApiError> {
    paths.ensure_dirs()?;
    let bytes = serde_json::to_vec_pretty(records).map_err(storage_err)?;
    atomic_write_bytes(&paths.runtime_file, &bytes)
}

pub fn append_shell_line(
    paths: &StoragePaths,
    profile_id: &str,
    line: &ShellLine,
    max_bytes: u64,
    max_rotated_files: u8,
) -> Result<(), ApiError> {
    paths.ensure_dirs()?;
    let log_path = paths.instance_log_path(profile_id);
    let formatted = format!(
        "[{}] [{:?}] [{:?}] {}\n",
        line.timestamp_utc, line.stream, line.level, line.text
    );
    let incoming_len = formatted.len() as u64;

    if log_path.exists() {
        let current_len = fs::metadata(&log_path).map(|m| m.len()).unwrap_or(0);
        if current_len.saturating_add(incoming_len) > max_bytes {
            rotate_log_files(&log_path, max_rotated_files)?;
        }
    }

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(storage_err)?;
    file.write_all(formatted.as_bytes()).map_err(storage_err)?;
    Ok(())
}

fn rotate_log_files(base_path: &Path, max_rotated_files: u8) -> Result<(), ApiError> {
    let keep = max_rotated_files.max(1);
    let oldest = rotated_path(base_path, keep);
    if oldest.exists() {
        fs::remove_file(&oldest).map_err(storage_err)?;
    }
    for idx in (1..keep).rev() {
        let src = rotated_path(base_path, idx);
        let dst = rotated_path(base_path, idx + 1);
        if src.exists() {
            fs::rename(&src, &dst).map_err(storage_err)?;
        }
    }
    if base_path.exists() {
        fs::rename(base_path, rotated_path(base_path, 1)).map_err(storage_err)?;
    }
    Ok(())
}

fn rotated_path(base_path: &Path, index: u8) -> PathBuf {
    let file_name = base_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("instance.log");
    base_path.with_file_name(format!("{file_name}.{index}"))
}

pub fn clear_instance_logs(paths: &StoragePaths, profile_id: &str) -> Result<(), ApiError> {
    let base = paths.instance_log_path(profile_id);
    if base.exists() {
        fs::remove_file(&base).map_err(storage_err)?;
    }
    for idx in 1..=20 {
        let rotated = rotated_path(&base, idx);
        if rotated.exists() {
            fs::remove_file(&rotated).map_err(storage_err)?;
        }
    }
    Ok(())
}

pub fn clean_old_rotated_logs(paths: &StoragePaths) -> Result<CleanLogsResult, ApiError> {
    paths.ensure_dirs()?;
    let mut deleted_files = 0usize;
    let mut freed_bytes = 0u64;

    for entry in fs::read_dir(&paths.logs_dir).map_err(storage_err)? {
        let entry = entry.map_err(storage_err)?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        // Active files end with ".log"; rotated files end with ".log.<N>"
        if let Some((_, suffix)) = name.rsplit_once(".log.") {
            if suffix.chars().all(|c| c.is_ascii_digit()) {
                let len = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                fs::remove_file(&path).map_err(storage_err)?;
                deleted_files += 1;
                freed_bytes = freed_bytes.saturating_add(len);
            }
        }
    }

    Ok(CleanLogsResult {
        deleted_files,
        freed_bytes,
    })
}

pub fn export_backup_zip(paths: &StoragePaths, target_zip: &Path) -> Result<(), ApiError> {
    paths.ensure_dirs()?;
    if !paths.config_file.exists() {
        return Err(ApiError::new(
            ApiErrorCode::StorageError,
            "Nenhum arquivo config.json encontrado para backup.",
        ));
    }
    let config_bytes = fs::read(&paths.config_file).map_err(storage_err)?;
    let tmp = target_zip.with_extension("zip.tmp");
    {
        let file = File::create(&tmp).map_err(storage_err)?;
        let mut zip = ZipWriter::new(file);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("config.json", options)
            .map_err(storage_err)?;
        zip.write_all(&config_bytes).map_err(storage_err)?;
        zip.finish().map_err(storage_err)?;
    }
    if target_zip.exists() {
        fs::remove_file(target_zip).map_err(storage_err)?;
    }
    fs::rename(&tmp, target_zip).map_err(storage_err)?;
    Ok(())
}

pub fn import_backup_zip(
    paths: &StoragePaths,
    source_zip: &Path,
) -> Result<PersistedConfig, ApiError> {
    paths.ensure_dirs()?;
    let file = File::open(source_zip).map_err(storage_err)?;
    let mut archive = ZipArchive::new(file).map_err(storage_err)?;
    let mut entry = archive.by_name("config.json").map_err(|_| {
        ApiError::new(
            ApiErrorCode::StorageError,
            "Pacote .zip inválido: arquivo config.json ausente.",
        )
    })?;

    let mut raw = String::new();
    entry.read_to_string(&mut raw).map_err(storage_err)?;
    let raw_val: serde_json::Value = serde_json::from_str(&raw).map_err(storage_err)?;
    let (migrated, _) = migrate_config_json(raw_val)?;
    let cfg: PersistedConfig = serde_json::from_value(migrated).map_err(storage_err)?;
    cfg.settings.validate()?;

    save_config(paths, &cfg)?;
    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::log_classifier::{LogLevel, ShellStream};
    use tempfile::TempDir;

    fn test_paths() -> (TempDir, StoragePaths) {
        let dir = TempDir::new().unwrap();
        let paths = StoragePaths::from_base_dir(dir.path().to_path_buf());
        (dir, paths)
    }

    #[test]
    fn corrupt_config_recovers_from_backup() {
        let (_dir, paths) = test_paths();
        let mut cfg = PersistedConfig::default();
        cfg.profiles[0].port = 8123;
        save_config(&paths, &cfg).unwrap();
        // Save a second time so .bak has port 8123
        save_config(&paths, &cfg).unwrap();

        fs::write(&paths.config_file, "{ invalid json !!!").unwrap();

        let (loaded, warning) = load_or_init_config(&paths).unwrap();
        assert!(warning.is_some());
        assert_eq!(loaded.profiles[0].port, 8123);
    }

    #[test]
    fn shell_logs_rotate_at_size_limit_and_clean_old_removes_rotated() {
        let (_dir, paths) = test_paths();
        let line = ShellLine {
            seq: 1,
            profile_id: "default".into(),
            timestamp_utc: "2026-11-18T12:00:00Z".into(),
            stream: ShellStream::Stdout,
            level: LogLevel::Info,
            text: "A".repeat(80),
            error_category: None,
        };

        for _ in 0..12 {
            append_shell_line(&paths, "default", &line, 250, 3).unwrap();
        }

        assert!(paths.instance_log_path("default").exists());
        assert!(rotated_path(&paths.instance_log_path("default"), 1).exists());

        let cleaned = clean_old_rotated_logs(&paths).unwrap();
        assert!(cleaned.deleted_files >= 1);
        assert!(cleaned.freed_bytes > 0);
        // Active .log remains intact
        assert!(paths.instance_log_path("default").exists());
    }

    #[test]
    fn backup_zip_export_and_import_roundtrip() {
        let (dir, paths) = test_paths();
        let mut cfg = PersistedConfig::default();
        cfg.profiles[0].context_size = 16384;
        save_config(&paths, &cfg).unwrap();

        let zip_path = dir.path().join("backup.zip");
        export_backup_zip(&paths, &zip_path).unwrap();
        assert!(zip_path.is_file());

        cfg.profiles[0].context_size = 2048;
        save_config(&paths, &cfg).unwrap();

        let restored = import_backup_zip(&paths, &zip_path).unwrap();
        assert_eq!(restored.profiles[0].context_size, 16384);
    }
}
