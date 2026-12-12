use crate::domain::config::{ApiError, ApiErrorCode, MIN_VRAM_CONTEXT_RESERVE_BYTES};
use crate::domain::profile::ProcessingMode;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VramSnapshot {
    pub gpu_name: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub gpu_temperature_c: Option<u32>,
    pub driver_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HostSystemStats {
    pub sys_ram_used_bytes: u64,
    pub sys_ram_free_bytes: u64,
    pub sys_ram_total_bytes: u64,
    pub cpu_logical_cores: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstanceMemoryUsage {
    pub profile_id: String,
    pub profile_name: String,
    pub port: u16,
    pub pid: Option<u32>,
    pub vram_bytes: u64,
    pub ram_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VramGuardResult {
    pub gpu_name: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub model_size_bytes: u64,
    pub context_reserve_bytes: u64,
    pub projected_remaining_bytes: i64,
    pub allowed: bool,
}

pub trait VramProvider: Send + Sync {
    fn read_vram(&self) -> Result<VramSnapshot, ApiError>;
}

pub fn evaluate_vram_guard(
    mode: ProcessingMode,
    model_size_bytes: u64,
    configured_reserve_bytes: u64,
    provider: &dyn VramProvider,
    active_gpu_instances: &[String],
) -> Result<Option<VramGuardResult>, ApiError> {
    if mode == ProcessingMode::CpuOnly {
        return Ok(None);
    }

    let reserve_bytes = configured_reserve_bytes.max(MIN_VRAM_CONTEXT_RESERVE_BYTES);
    let snapshot = provider.read_vram()?;

    let free_i64 = i64::try_from(snapshot.free_bytes).unwrap_or(i64::MAX);
    let model_i64 = i64::try_from(model_size_bytes).unwrap_or(i64::MAX);
    let reserve_i64 = i64::try_from(reserve_bytes).unwrap_or(i64::MAX);
    let projected_remaining = free_i64.saturating_sub(model_i64);
    let allowed = projected_remaining >= reserve_i64;

    if !allowed {
        let required_total = model_size_bytes.saturating_add(reserve_bytes);
        let mut details = HashMap::<String, Value>::new();
        details.insert("gpu_name".into(), json!(snapshot.gpu_name));
        details.insert("total_bytes".into(), json!(snapshot.total_bytes));
        details.insert("used_bytes".into(), json!(snapshot.used_bytes));
        details.insert("free_bytes".into(), json!(snapshot.free_bytes));
        details.insert("model_size_bytes".into(), json!(model_size_bytes));
        details.insert("context_reserve_bytes".into(), json!(reserve_bytes));
        details.insert("required_bytes".into(), json!(required_total));
        details.insert(
            "projected_remaining_bytes".into(),
            json!(projected_remaining),
        );
        details.insert("active_gpu_instances".into(), json!(active_gpu_instances));

        let free_gb = snapshot.free_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
        let req_gb = required_total as f64 / (1024.0 * 1024.0 * 1024.0);
        let res_gb = reserve_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
        let active_note = if active_gpu_instances.is_empty() {
            "Nenhuma outra instância GPU ativa (uso atual do SO/monitores).".to_string()
        } else {
            format!(
                "Instâncias GPU ativas: {}.",
                active_gpu_instances.join(", ")
            )
        };

        return Err(ApiError::new(
            ApiErrorCode::VramInsufficient,
            format!(
                "VRAM livre insuficiente: necessário {req_gb:.2} GB (incluindo reserva de {res_gb:.2} GB para contexto), mas há {free_gb:.2} GB livres. {active_note}"
            ),
        )
        .with_details(details));
    }

    Ok(Some(VramGuardResult {
        gpu_name: snapshot.gpu_name,
        total_bytes: snapshot.total_bytes,
        used_bytes: snapshot.used_bytes,
        free_bytes: snapshot.free_bytes,
        model_size_bytes,
        context_reserve_bytes: reserve_bytes,
        projected_remaining_bytes: projected_remaining,
        allowed: true,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockVramProvider {
        result: Result<VramSnapshot, ApiError>,
    }

    impl VramProvider for MockVramProvider {
        fn read_vram(&self) -> Result<VramSnapshot, ApiError> {
            self.result.clone()
        }
    }

    const GIB: u64 = 1024 * 1024 * 1024;

    fn rtx3060_with_11gb_free() -> MockVramProvider {
        MockVramProvider {
            result: Ok(VramSnapshot {
                gpu_name: "NVIDIA GeForce RTX 3060".into(),
                total_bytes: 12 * GIB,
                used_bytes: GIB,      // ~1 GB monitors/desktop
                free_bytes: 11 * GIB, // ~11 GB real free
                gpu_temperature_c: Some(49),
                driver_version: Some("555.85".into()),
            }),
        }
    }

    #[test]
    fn rtx3060_blocks_9_5gb_model_leaving_under_2gb_reserve() {
        let provider = rtx3060_with_11gb_free();
        let model_bytes = (9.5 * GIB as f64) as u64;
        let err = evaluate_vram_guard(
            ProcessingMode::Gpu,
            model_bytes,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            &provider,
            &["Perfil Padrão (8080)".into()],
        )
        .unwrap_err();

        assert_eq!(err.code, ApiErrorCode::VramInsufficient);
        let details = err.details.expect("details must be attached");
        assert_eq!(details["context_reserve_bytes"], json!(2 * GIB));
        assert!(details["projected_remaining_bytes"].as_i64().unwrap() < (2 * GIB) as i64);
    }

    #[test]
    fn rtx3060_allows_8gb_model_leaving_3gb_free() {
        let provider = rtx3060_with_11gb_free();
        let res = evaluate_vram_guard(
            ProcessingMode::Gpu,
            8 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            &provider,
            &[],
        )
        .unwrap()
        .expect("GPU mode returns VramGuardResult");

        assert!(res.allowed);
        assert_eq!(res.context_reserve_bytes, 2 * GIB);
        assert_eq!(res.projected_remaining_bytes, (3 * GIB) as i64);
    }

    #[test]
    fn reserve_floor_is_never_below_2_gib() {
        let provider = rtx3060_with_11gb_free();
        // Attempt passing 512 MiB reserve -> must enforce 2 GiB floor
        let err = evaluate_vram_guard(
            ProcessingMode::Gpu,
            10 * GIB,
            512 * 1024 * 1024,
            &provider,
            &[],
        )
        .unwrap_err();

        assert_eq!(err.code, ApiErrorCode::VramInsufficient);
        assert_eq!(
            err.details.unwrap()["context_reserve_bytes"],
            json!(2 * GIB)
        );
    }

    #[test]
    fn vram_read_error_blocks_gpu_but_allows_cpu_only() {
        let failing = MockVramProvider {
            result: Err(ApiError::new(
                ApiErrorCode::VramReadFailed,
                "Driver NVML indisponível",
            )),
        };

        let gpu_err = evaluate_vram_guard(
            ProcessingMode::Gpu,
            4 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            &failing,
            &[],
        )
        .unwrap_err();
        assert_eq!(gpu_err.code, ApiErrorCode::VramReadFailed);

        let cpu_ok = evaluate_vram_guard(
            ProcessingMode::CpuOnly,
            4 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            &failing,
            &[],
        )
        .unwrap();
        assert!(cpu_ok.is_none());
    }

    #[test]
    fn host_system_stats_and_instance_memory_usage_serialize() {
        let stats = HostSystemStats {
            sys_ram_used_bytes: 12 * GIB,
            sys_ram_free_bytes: 20 * GIB,
            sys_ram_total_bytes: 32 * GIB,
            cpu_logical_cores: 16,
        };
        let stats_json = serde_json::to_value(&stats).unwrap();
        assert_eq!(stats_json["sys_ram_free_bytes"], json!(20 * GIB));

        let usage = InstanceMemoryUsage {
            profile_id: "default".into(),
            profile_name: "Principal".into(),
            port: 8080,
            pid: Some(4242),
            vram_bytes: 6 * GIB,
            ram_bytes: 2 * GIB,
        };
        let roundtrip: InstanceMemoryUsage =
            serde_json::from_value(serde_json::to_value(&usage).unwrap()).unwrap();
        assert_eq!(roundtrip, usage);
    }
}
