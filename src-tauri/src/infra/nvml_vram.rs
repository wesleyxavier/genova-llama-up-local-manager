use crate::domain::config::{ApiError, ApiErrorCode};
use crate::domain::vram::{HostSystemStats, VramProvider, VramSnapshot};
use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
use nvml_wrapper::Nvml;
use std::path::Path;
use sysinfo::System;

pub struct NvmlVramProvider;

impl NvmlVramProvider {
    fn open_nvml() -> Result<Nvml, ApiError> {
        if let Ok(nvml) = Nvml::init() {
            return Ok(nvml);
        }

        let candidates = [
            r"C:\Windows\System32\nvml.dll",
            r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll",
        ];

        for path in candidates {
            if Path::new(path).is_file() {
                if let Ok(nvml) = Nvml::builder().lib_path(path.as_ref()).init() {
                    return Ok(nvml);
                }
            }
        }

        Err(ApiError::new(
            ApiErrorCode::VramReadFailed,
            "Não foi possível inicializar a NVML (nvml.dll) para ler a VRAM da GPU. Perfis GPU estão bloqueados; perfis Somente CPU continuam disponíveis.",
        ))
    }
}

impl VramProvider for NvmlVramProvider {
    fn read_vram(&self) -> Result<VramSnapshot, ApiError> {
        let nvml = Self::open_nvml()?;
        let device = nvml.device_by_index(0).map_err(|e| {
            ApiError::new(
                ApiErrorCode::VramReadFailed,
                format!("Nenhuma GPU NVIDIA acessível no índice 0: {e}"),
            )
        })?;

        let mem = device.memory_info().map_err(|e| {
            ApiError::new(
                ApiErrorCode::VramReadFailed,
                format!("Falha ao consultar memória livre da GPU: {e}"),
            )
        })?;

        let gpu_name = device
            .name()
            .unwrap_or_else(|_| "NVIDIA GPU (Desconhecida)".to_string());
        let gpu_temperature_c = device.temperature(TemperatureSensor::Gpu).ok();
        let driver_version = nvml.sys_driver_version().ok();

        Ok(VramSnapshot {
            gpu_name,
            total_bytes: mem.total,
            used_bytes: mem.used,
            free_bytes: mem.free,
            gpu_temperature_c,
            driver_version,
        })
    }
}

pub fn read_host_system_stats() -> HostSystemStats {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
    HostSystemStats {
        sys_ram_used_bytes: sys.used_memory(),
        sys_ram_total_bytes: sys.total_memory(),
        cpu_logical_cores: u16::try_from(sys.cpus().len()).unwrap_or(1),
    }
}
