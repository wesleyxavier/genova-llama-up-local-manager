use crate::domain::config::{ApiError, ApiErrorCode};
use crate::domain::vram::{HostSystemStats, VramProvider, VramSnapshot};
use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
use nvml_wrapper::enums::device::UsedGpuMemory;
use nvml_wrapper::struct_wrappers::device::ProcessInfo;
use nvml_wrapper::Nvml;
use std::collections::HashMap;
use std::path::Path;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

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
        sys_ram_free_bytes: sys.available_memory(),
        sys_ram_total_bytes: sys.total_memory(),
        cpu_logical_cores: u16::try_from(sys.cpus().len()).unwrap_or(1),
    }
}

fn merge_nvml_process_vram(map: &mut HashMap<u32, u64>, processes: &[ProcessInfo]) {
    for proc_info in processes {
        if let UsedGpuMemory::Used(bytes) = proc_info.used_gpu_memory {
            if bytes > 0 {
                map.entry(proc_info.pid)
                    .and_modify(|existing| *existing = (*existing).max(bytes))
                    .or_insert(bytes);
            }
        }
    }
}

/// Reads per-PID GPU VRAM usage (in bytes) from NVML compute and graphics processes on GPU 0.
/// Returns an empty map when NVML is unavailable or the driver reports `UsedGpuMemory::Unavailable` (e.g., WDDM).
pub fn read_gpu_process_vram_map() -> HashMap<u32, u64> {
    let mut usage = HashMap::new();
    let Ok(nvml) = NvmlVramProvider::open_nvml() else {
        return usage;
    };
    let Ok(device) = nvml.device_by_index(0) else {
        return usage;
    };

    if let Ok(compute) = device.running_compute_processes() {
        merge_nvml_process_vram(&mut usage, &compute);
    }
    if let Ok(graphics) = device.running_graphics_processes() {
        merge_nvml_process_vram(&mut usage, &graphics);
    }

    usage
}

/// Reads VRAM usage (in bytes) for a single PID via NVML, falling back to `fallback_bytes` when unavailable.
pub fn read_process_vram_bytes(pid: u32, fallback_bytes: u64) -> u64 {
    read_gpu_process_vram_map()
        .get(&pid)
        .copied()
        .unwrap_or(fallback_bytes)
}

/// Reads resident RAM usage (in bytes) for the requested PIDs via `sysinfo`.
pub fn read_process_ram_map(pids: &[u32]) -> HashMap<u32, u64> {
    if pids.is_empty() {
        return HashMap::new();
    }

    let sys_pids: Vec<Pid> = pids.iter().map(|&pid| Pid::from_u32(pid)).collect();
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&sys_pids),
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );

    pids.iter()
        .filter_map(|&pid| {
            sys.process(Pid::from_u32(pid))
                .map(|proc_info| (pid, proc_info.memory()))
        })
        .collect()
}

/// Reads resident RAM usage (in bytes) for a single PID via `sysinfo`, returning `0` if not found.
pub fn read_process_ram_bytes(pid: u32) -> u64 {
    read_process_ram_map(&[pid]).get(&pid).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_system_stats_populates_free_ram() {
        let stats = read_host_system_stats();
        assert!(stats.sys_ram_total_bytes > 0);
        assert!(stats.sys_ram_free_bytes <= stats.sys_ram_total_bytes);
    }

    #[test]
    fn process_ram_reads_current_process_and_handles_empty_input() {
        assert!(read_process_ram_map(&[]).is_empty());
        let current_pid = std::process::id();
        let ram = read_process_ram_bytes(current_pid);
        assert!(ram > 0);
    }

    #[test]
    fn merge_nvml_process_vram_ignores_unavailable_and_keeps_max() {
        let compute = vec![
            ProcessInfo {
                pid: 100,
                used_gpu_memory: UsedGpuMemory::Used(512),
                gpu_instance_id: None,
                compute_instance_id: None,
            },
            ProcessInfo {
                pid: 200,
                used_gpu_memory: UsedGpuMemory::Unavailable,
                gpu_instance_id: None,
                compute_instance_id: None,
            },
        ];
        let graphics = vec![ProcessInfo {
            pid: 100,
            used_gpu_memory: UsedGpuMemory::Used(1024),
            gpu_instance_id: None,
            compute_instance_id: None,
        }];

        let mut map = HashMap::new();
        merge_nvml_process_vram(&mut map, &compute);
        merge_nvml_process_vram(&mut map, &graphics);

        assert_eq!(map.get(&100), Some(&1024));
        assert_eq!(map.get(&200), None);
    }
}
