use crate::domain::config::{ApiError, ApiErrorCode};
use crate::domain::profile::{KvCacheType, ProcessingMode, Profile, ProfileInput, ProfileRole};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

pub const DEFAULT_VRAM_OVERHEAD_BYTES: u64 = 350 * 1024 * 1024; // 350 MiB
const DEFAULT_HYBRID_DENSE_RATIO: f64 = 0.20;
const GGUF_MAGIC: &[u8; 4] = b"GGUF";
const MAX_GGUF_KV_COUNT: u64 = 16_384;
const MAX_GGUF_TENSOR_COUNT: u64 = 32_768;
const MAX_GGUF_STRING_LEN: u64 = 1_048_576;
const MAX_GGUF_ARRAY_LEN: u64 = 1_048_576;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum MemoryEstimateStatus {
    Ok,
    VramLowWarning,
    VramUnavailableWarning,
    RamInsufficient,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemoryEstimate {
    pub vram_layers_bytes: u64,
    pub vram_kv_cache_bytes: u64,
    pub vram_overhead_bytes: u64,
    pub vram_total_bytes: u64,
    pub ram_weights_bytes: u64,
    pub ram_total_bytes: u64,
    pub vram_free_bytes: Option<u64>,
    pub ram_free_bytes: u64,
    pub effective_vram_reserve_bytes: u64,
    pub vram_deficit_bytes: u64,
    pub ram_deficit_bytes: u64,
    pub status: MemoryEstimateStatus,
    pub message: Option<String>,
}

impl MemoryEstimate {
    pub fn to_ram_insufficient_error(&self) -> Option<ApiError> {
        if self.status != MemoryEstimateStatus::RamInsufficient {
            return None;
        }
        let mut details = HashMap::<String, Value>::new();
        details.insert("estimated_ram_bytes".into(), json!(self.ram_total_bytes));
        details.insert("free_ram_bytes".into(), json!(self.ram_free_bytes));
        details.insert("deficit_bytes".into(), json!(self.ram_deficit_bytes));
        Some(
            ApiError::new(
                ApiErrorCode::RamInsufficient,
                self.message.clone().unwrap_or_else(|| {
                    "RAM livre insuficiente para carregar os pesos do modelo.".to_string()
                }),
            )
            .with_details(details),
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GgufMetadata {
    pub architecture: Option<String>,
    pub n_layer: Option<u32>,
    pub n_head: Option<u32>,
    pub n_head_kv: Option<f64>,
    pub head_dim_k: Option<u32>,
    pub head_dim_v: Option<u32>,
    pub n_embd: Option<u32>,
    pub expert_count: Option<u32>,
    pub dense_weight_ratio: Option<f64>,
}

struct EstimateParams<'a> {
    role: ProfileRole,
    processing_mode: ProcessingMode,
    model_path: &'a str,
    moe_cache_mib: Option<u32>,
    draft_model_path: Option<&'a str>,
    draft_ngl: Option<u16>,
    mmproj_path: Option<&'a str>,
    mmproj_cpu: bool,
    context_size: u32,
    parallel: Option<i16>,
    cache_type_k: Option<KvCacheType>,
    cache_type_v: Option<KvCacheType>,
}

fn read_u8<R: Read>(r: &mut R) -> Option<u8> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b).ok()?;
    Some(b[0])
}

fn read_u16<R: Read>(r: &mut R) -> Option<u16> {
    let mut b = [0u8; 2];
    r.read_exact(&mut b).ok()?;
    Some(u16::from_le_bytes(b))
}

fn read_u32<R: Read>(r: &mut R) -> Option<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    Some(u32::from_le_bytes(b))
}

fn read_u64<R: Read>(r: &mut R) -> Option<u64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b).ok()?;
    Some(u64::from_le_bytes(b))
}

fn read_i32<R: Read>(r: &mut R) -> Option<i32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    Some(i32::from_le_bytes(b))
}

fn read_i64<R: Read>(r: &mut R) -> Option<i64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b).ok()?;
    Some(i64::from_le_bytes(b))
}

fn skip_bytes<R: Read>(r: &mut R, len: u64) -> Option<()> {
    let mut limited = r.take(len);
    let copied = std::io::copy(&mut limited, &mut std::io::sink()).ok()?;
    if copied == len {
        Some(())
    } else {
        None
    }
}

fn read_gguf_string<R: Read>(r: &mut R) -> Option<String> {
    let len = read_u64(r)?;
    if len > MAX_GGUF_STRING_LEN {
        return None;
    }
    let mut buf = vec![0u8; len as usize];
    r.read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
}

fn gguf_fixed_type_size(val_type: u32) -> Option<u64> {
    match val_type {
        0 | 1 | 7 => Some(1), // UINT8, INT8, BOOL
        2 | 3 => Some(2),     // UINT16, INT16
        4..=6 => Some(4),     // UINT32, INT32, FLOAT32
        10..=12 => Some(8),   // UINT64, INT64, FLOAT64
        _ => None,
    }
}

fn read_gguf_int_as_u32<R: Read>(r: &mut R, val_type: u32) -> Option<u32> {
    match val_type {
        0 => read_u8(r).map(u32::from),
        1 => read_u8(r).and_then(|v| u32::try_from(v as i8).ok()),
        2 => read_u16(r).map(u32::from),
        3 => read_u16(r).and_then(|v| u32::try_from(v as i16).ok()),
        4 => read_u32(r),
        5 => read_i32(r).and_then(|v| u32::try_from(v).ok()),
        10 => read_u64(r).and_then(|v| u32::try_from(v).ok()),
        11 => read_i64(r).and_then(|v| u32::try_from(v).ok()),
        _ => None,
    }
}

fn skip_gguf_value<R: Read>(r: &mut R, val_type: u32, depth: u8) -> Option<()> {
    if depth > 4 {
        return None;
    }
    if let Some(sz) = gguf_fixed_type_size(val_type) {
        return skip_bytes(r, sz);
    }
    match val_type {
        8 => {
            let len = read_u64(r)?;
            if len > MAX_GGUF_STRING_LEN {
                return None;
            }
            skip_bytes(r, len)
        }
        9 => {
            let elem_type = read_u32(r)?;
            let count = read_u64(r)?;
            if count > MAX_GGUF_ARRAY_LEN {
                return None;
            }
            if let Some(sz) = gguf_fixed_type_size(elem_type) {
                let total = count.checked_mul(sz)?;
                skip_bytes(r, total)
            } else {
                for _ in 0..count {
                    skip_gguf_value(r, elem_type, depth + 1)?;
                }
                Some(())
            }
        }
        _ => None,
    }
}

fn read_head_count_kv_value<R: Read>(r: &mut R, val_type: u32) -> Option<f64> {
    if val_type == 9 {
        let elem_type = read_u32(r)?;
        let count = read_u64(r)?;
        if count == 0 || count > MAX_GGUF_ARRAY_LEN {
            return None;
        }
        let mut sum: f64 = 0.0;
        let mut valid_count: u64 = 0;
        for _ in 0..count {
            if let Some(v) = read_gguf_int_as_u32(r, elem_type) {
                sum += f64::from(v);
                valid_count += 1;
            } else {
                skip_gguf_value(r, elem_type, 1)?;
            }
        }
        if valid_count > 0 {
            Some(sum / (valid_count as f64))
        } else {
            None
        }
    } else {
        read_gguf_int_as_u32(r, val_type).map(f64::from)
    }
}

fn matches_arch_suffix(key: &str, arch: Option<&str>, suffix: &str) -> bool {
    if let Some(a) = arch {
        if key == format!("{a}.{suffix}") {
            return true;
        }
    }
    !key.contains("vision") && !key.contains("clip") && key.ends_with(&format!(".{suffix}"))
}

fn is_expert_tensor(name: &str) -> bool {
    name.contains("_exp.")
        || name.contains("_exps.")
        || name.contains(".experts.")
        || name.contains("ffn_gate_exp")
        || name.contains("ffn_up_exp")
        || name.contains("ffn_down_exp")
}

/// Parses lightweight metadata and optional tensor-split ratio from a GGUF v2/v3 header stream.
pub fn parse_gguf_header<R: Read>(
    reader: &mut R,
    _file_size_bytes: Option<u64>,
) -> Option<GgufMetadata> {
    let mut magic = [0u8; 4];
    reader.read_exact(&mut magic).ok()?;
    if &magic != GGUF_MAGIC {
        return None;
    }

    let version = read_u32(reader)?;
    if version != 2 && version != 3 {
        return None;
    }

    let tensor_count = read_u64(reader)?;
    let kv_count = read_u64(reader)?;
    if kv_count > MAX_GGUF_KV_COUNT {
        return None;
    }

    let mut meta = GgufMetadata {
        architecture: None,
        n_layer: None,
        n_head: None,
        n_head_kv: None,
        head_dim_k: None,
        head_dim_v: None,
        n_embd: None,
        expert_count: None,
        dense_weight_ratio: None,
    };

    for _ in 0..kv_count {
        let key = read_gguf_string(reader)?;
        let val_type = read_u32(reader)?;

        if key == "general.architecture" && val_type == 8 {
            meta.architecture = read_gguf_string(reader);
            continue;
        }

        let arch = meta.architecture.as_deref();
        if matches_arch_suffix(&key, arch, "block_count") {
            if let Some(v) = read_gguf_int_as_u32(reader, val_type) {
                meta.n_layer = Some(v);
                continue;
            }
        } else if matches_arch_suffix(&key, arch, "attention.head_count") {
            if let Some(v) = read_gguf_int_as_u32(reader, val_type) {
                meta.n_head = Some(v);
                continue;
            }
        } else if matches_arch_suffix(&key, arch, "attention.head_count_kv") {
            if let Some(v) = read_head_count_kv_value(reader, val_type) {
                meta.n_head_kv = Some(v);
                continue;
            }
        } else if matches_arch_suffix(&key, arch, "attention.key_length") {
            if let Some(v) = read_gguf_int_as_u32(reader, val_type) {
                meta.head_dim_k = Some(v);
                continue;
            }
        } else if matches_arch_suffix(&key, arch, "attention.value_length") {
            if let Some(v) = read_gguf_int_as_u32(reader, val_type) {
                meta.head_dim_v = Some(v);
                continue;
            }
        } else if matches_arch_suffix(&key, arch, "embedding_length") {
            if let Some(v) = read_gguf_int_as_u32(reader, val_type) {
                meta.n_embd = Some(v);
                continue;
            }
        } else if matches_arch_suffix(&key, arch, "expert_count") {
            if let Some(v) = read_gguf_int_as_u32(reader, val_type) {
                if v > 0 {
                    meta.expert_count = Some(v);
                }
                continue;
            }
        }

        skip_gguf_value(reader, val_type, 0)?;
    }

    if tensor_count > 1 && tensor_count <= MAX_GGUF_TENSOR_COUNT {
        let mut tensors: Vec<(u64, bool)> = Vec::with_capacity(tensor_count as usize);
        let mut parsed_all = true;
        for _ in 0..tensor_count {
            let Some(name) = read_gguf_string(reader) else {
                parsed_all = false;
                break;
            };
            let Some(n_dims) = read_u32(reader) else {
                parsed_all = false;
                break;
            };
            if n_dims > 8 {
                parsed_all = false;
                break;
            }
            if skip_bytes(reader, u64::from(n_dims) * 8 + 4).is_none() {
                parsed_all = false;
                break;
            }
            let Some(offset) = read_u64(reader) else {
                parsed_all = false;
                break;
            };
            tensors.push((offset, is_expert_tensor(&name)));
        }

        if parsed_all && tensors.len() >= 2 {
            tensors.sort_by_key(|(offset, _)| *offset);
            let mut non_expert_bytes: u64 = 0;
            let mut expert_bytes: u64 = 0;
            for pair in tensors.windows(2) {
                let span = pair[1].0.saturating_sub(pair[0].0);
                if pair[0].1 {
                    expert_bytes = expert_bytes.saturating_add(span);
                } else {
                    non_expert_bytes = non_expert_bytes.saturating_add(span);
                }
            }
            let total = non_expert_bytes.saturating_add(expert_bytes);
            if expert_bytes > 0 && total > 0 {
                let ratio = (non_expert_bytes as f64 / total as f64).clamp(0.05, 0.95);
                meta.dense_weight_ratio = Some(ratio);
            }
        }
    }

    Some(meta)
}

pub fn read_gguf_metadata(path: &Path) -> Option<GgufMetadata> {
    let file = File::open(path).ok()?;
    let file_size = file.metadata().ok().map(|m| m.len());
    let mut reader = BufReader::new(file);
    parse_gguf_header(&mut reader, file_size)
}

pub fn kv_bytes_per_element(cache_type: Option<KvCacheType>) -> f64 {
    match cache_type {
        None | Some(KvCacheType::F16 | KvCacheType::Bf16) => 2.0,
        Some(KvCacheType::Q8_0) => 34.0 / 32.0,
        Some(KvCacheType::Q4_0) => 18.0 / 32.0,
    }
}

pub fn estimate_kv_cache_bytes(
    meta: Option<&GgufMetadata>,
    model_bytes: u64,
    context_size: u32,
    parallel: Option<i16>,
    cache_type_k: Option<KvCacheType>,
    cache_type_v: Option<KvCacheType>,
) -> u64 {
    let slots = parallel.filter(|&p| p > 0).unwrap_or(1) as f64;
    let ctx = f64::from(context_size);
    let bytes_k = kv_bytes_per_element(cache_type_k);
    let bytes_v = kv_bytes_per_element(cache_type_v);

    if let Some(m) = meta {
        if let (Some(n_layer), Some(n_head_kv)) = (m.n_layer, m.n_head_kv) {
            if n_layer > 0 && n_head_kv > 0.0 {
                let inferred_head_dim = match (m.n_embd, m.n_head) {
                    (Some(embd), Some(heads)) if heads > 0 => embd / heads,
                    _ => 128,
                };
                let k_dim = m.head_dim_k.unwrap_or(inferred_head_dim).max(1);
                let v_dim = m.head_dim_v.unwrap_or(k_dim).max(1);
                let total = f64::from(n_layer)
                    * n_head_kv
                    * ctx
                    * slots
                    * (f64::from(k_dim) * bytes_k + f64::from(v_dim) * bytes_v);
                return total.round().max(0.0) as u64;
            }
        }
    }

    if model_bytes == 0 {
        return 0;
    }

    let model_gib = (model_bytes as f64 / (1024.0 * 1024.0 * 1024.0)).clamp(0.5, 100.0);
    let elems_per_token = model_gib * 8192.0;
    (elems_per_token * ctx * slots * (bytes_k + bytes_v))
        .round()
        .max(0.0) as u64
}

fn read_file_size(path_opt: Option<&str>) -> u64 {
    let Some(raw) = path_opt else {
        return 0;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return 0;
    }
    std::fs::metadata(Path::new(trimmed))
        .map(|m| m.len())
        .unwrap_or(0)
}

fn format_gb_ptbr(bytes: u64) -> String {
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    format!("{gb:.1}").replace('.', ",")
}

fn estimate_with_params(
    params: &EstimateParams<'_>,
    vram_free_bytes: Option<u64>,
    ram_free_bytes: u64,
    vram_reserve_bytes: u64,
    vram_tolerance_bytes: u64,
) -> MemoryEstimate {
    let model_trimmed = params.model_path.trim();
    let model_bytes = read_file_size(Some(model_trimmed));
    let model_meta = if model_trimmed.is_empty() {
        None
    } else {
        read_gguf_metadata(Path::new(model_trimmed))
    };

    let draft_bytes = if params.role == ProfileRole::Embedding {
        0
    } else {
        read_file_size(params.draft_model_path)
    };
    let mmproj_bytes = read_file_size(params.mmproj_path);

    let kv_cache_bytes = estimate_kv_cache_bytes(
        model_meta.as_ref(),
        model_bytes,
        params.context_size,
        params.parallel,
        params.cache_type_k,
        params.cache_type_v,
    );

    let draft_on_cpu =
        params.processing_mode == ProcessingMode::CpuOnly || params.draft_ngl == Some(0);
    let mmproj_on_cpu = params.processing_mode == ProcessingMode::CpuOnly || params.mmproj_cpu;

    let (draft_vram, draft_ram) = if draft_on_cpu {
        (0, draft_bytes)
    } else {
        (draft_bytes, 0)
    };
    let (mmproj_vram, mmproj_ram) = if mmproj_on_cpu {
        (0, mmproj_bytes)
    } else {
        (mmproj_bytes, 0)
    };

    let (
        vram_layers_bytes,
        vram_kv_cache_bytes,
        vram_overhead_bytes,
        vram_total_bytes,
        ram_weights_bytes,
        ram_total_bytes,
    ) = match params.processing_mode {
        ProcessingMode::Gpu => {
            let layers = model_bytes
                .saturating_add(draft_vram)
                .saturating_add(mmproj_vram);
            let overhead = DEFAULT_VRAM_OVERHEAD_BYTES;
            let vram_total = layers
                .saturating_add(kv_cache_bytes)
                .saturating_add(overhead);
            let ram_weights = draft_ram.saturating_add(mmproj_ram);
            (
                layers,
                kv_cache_bytes,
                overhead,
                vram_total,
                ram_weights,
                ram_weights,
            )
        }
        ProcessingMode::CpuOnly => {
            let ram_weights = model_bytes
                .saturating_add(draft_bytes)
                .saturating_add(mmproj_bytes);
            let ram_total = ram_weights
                .saturating_add(kv_cache_bytes)
                .saturating_add(DEFAULT_VRAM_OVERHEAD_BYTES);
            (0, 0, 0, 0, ram_weights, ram_total)
        }
        ProcessingMode::Hybrid => {
            let dense_ratio = model_meta
                .as_ref()
                .and_then(|m| m.dense_weight_ratio)
                .unwrap_or(DEFAULT_HYBRID_DENSE_RATIO);
            let dense_bytes = ((model_bytes as f64) * dense_ratio).round().max(0.0) as u64;
            let expert_bytes = model_bytes.saturating_sub(dense_bytes);
            let moe_cache_bytes =
                u64::from(params.moe_cache_mib.unwrap_or(0)).saturating_mul(1024 * 1024);

            let layers = dense_bytes
                .saturating_add(moe_cache_bytes)
                .saturating_add(draft_vram)
                .saturating_add(mmproj_vram);
            let overhead = DEFAULT_VRAM_OVERHEAD_BYTES;
            let vram_total = layers
                .saturating_add(kv_cache_bytes)
                .saturating_add(overhead);
            let ram_weights = expert_bytes
                .saturating_add(draft_ram)
                .saturating_add(mmproj_ram);
            (
                layers,
                kv_cache_bytes,
                overhead,
                vram_total,
                ram_weights,
                ram_weights,
            )
        }
    };

    let effective_vram_reserve_bytes = vram_reserve_bytes.saturating_sub(vram_tolerance_bytes);

    let vram_deficit_bytes = if params.processing_mode == ProcessingMode::CpuOnly {
        0
    } else if let Some(free_vram) = vram_free_bytes {
        vram_total_bytes
            .saturating_add(effective_vram_reserve_bytes)
            .saturating_sub(free_vram)
    } else {
        0
    };

    let ram_deficit_bytes = if matches!(
        params.processing_mode,
        ProcessingMode::CpuOnly | ProcessingMode::Hybrid
    ) {
        ram_total_bytes.saturating_sub(ram_free_bytes)
    } else {
        0
    };

    let (status, message) = if ram_deficit_bytes > 0 {
        (
            MemoryEstimateStatus::RamInsufficient,
            Some(format!(
                "RAM livre insuficiente: necessário {} GB, disponível {} GB (faltam {} GB).",
                format_gb_ptbr(ram_total_bytes),
                format_gb_ptbr(ram_free_bytes),
                format_gb_ptbr(ram_deficit_bytes)
            )),
        )
    } else if params.processing_mode != ProcessingMode::CpuOnly && vram_free_bytes.is_none() {
        (
            MemoryEstimateStatus::VramUnavailableWarning,
            Some("Leitura de VRAM indisponível (aviso).".to_string()),
        )
    } else if vram_deficit_bytes > 0 {
        (
            MemoryEstimateStatus::VramLowWarning,
            Some(format!(
                "Pouca VRAM · faltam {} GB (aviso)",
                format_gb_ptbr(vram_deficit_bytes)
            )),
        )
    } else {
        (MemoryEstimateStatus::Ok, None)
    };

    MemoryEstimate {
        vram_layers_bytes,
        vram_kv_cache_bytes,
        vram_overhead_bytes,
        vram_total_bytes,
        ram_weights_bytes,
        ram_total_bytes,
        vram_free_bytes,
        ram_free_bytes,
        effective_vram_reserve_bytes,
        vram_deficit_bytes,
        ram_deficit_bytes,
        status,
        message,
    }
}

pub fn estimate_profile_memory(
    profile: &ProfileInput,
    vram_free_bytes: Option<u64>,
    ram_free_bytes: u64,
    vram_reserve_bytes: u64,
    vram_tolerance_bytes: u64,
) -> MemoryEstimate {
    let params = EstimateParams {
        role: profile.role,
        processing_mode: profile.processing_mode,
        model_path: &profile.model_path,
        moe_cache_mib: profile.moe_cache_mib,
        draft_model_path: profile.draft_model_path.as_deref(),
        draft_ngl: profile.draft_ngl,
        mmproj_path: profile.mmproj_path.as_deref(),
        mmproj_cpu: profile.mmproj_cpu,
        context_size: profile.context_size,
        parallel: profile.parallel,
        cache_type_k: profile.cache_type_k,
        cache_type_v: profile.cache_type_v,
    };
    estimate_with_params(
        &params,
        vram_free_bytes,
        ram_free_bytes,
        vram_reserve_bytes,
        vram_tolerance_bytes,
    )
}

pub fn estimate_saved_profile_memory(
    profile: &Profile,
    vram_free_bytes: Option<u64>,
    ram_free_bytes: u64,
    vram_reserve_bytes: u64,
    vram_tolerance_bytes: u64,
) -> MemoryEstimate {
    let params = EstimateParams {
        role: profile.role,
        processing_mode: profile.processing_mode,
        model_path: &profile.model_path,
        moe_cache_mib: profile.moe_cache_mib,
        draft_model_path: profile.draft_model_path.as_deref(),
        draft_ngl: profile.draft_ngl,
        mmproj_path: profile.mmproj_path.as_deref(),
        mmproj_cpu: profile.mmproj_cpu,
        context_size: profile.context_size,
        parallel: profile.parallel,
        cache_type_k: profile.cache_type_k,
        cache_type_v: profile.cache_type_v,
    };
    estimate_with_params(
        &params,
        vram_free_bytes,
        ram_free_bytes,
        vram_reserve_bytes,
        vram_tolerance_bytes,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::config::{DEFAULT_VRAM_TOLERANCE_BYTES, MIN_VRAM_CONTEXT_RESERVE_BYTES};
    use std::io::Cursor;
    use tempfile::NamedTempFile;

    const GIB: u64 = 1024 * 1024 * 1024;
    const MIB: u64 = 1024 * 1024;

    fn push_gguf_str(buf: &mut Vec<u8>, s: &str) {
        buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
        buf.extend_from_slice(s.as_bytes());
    }

    fn push_kv_str(buf: &mut Vec<u8>, key: &str, val: &str) {
        push_gguf_str(buf, key);
        buf.extend_from_slice(&8u32.to_le_bytes()); // STRING
        push_gguf_str(buf, val);
    }

    fn push_kv_u32(buf: &mut Vec<u8>, key: &str, val: u32) {
        push_gguf_str(buf, key);
        buf.extend_from_slice(&4u32.to_le_bytes()); // UINT32
        buf.extend_from_slice(&val.to_le_bytes());
    }

    fn push_kv_u32_array(buf: &mut Vec<u8>, key: &str, vals: &[u32]) {
        push_gguf_str(buf, key);
        buf.extend_from_slice(&9u32.to_le_bytes()); // ARRAY
        buf.extend_from_slice(&4u32.to_le_bytes()); // elem_type = UINT32
        buf.extend_from_slice(&(vals.len() as u64).to_le_bytes());
        for &v in vals {
            buf.extend_from_slice(&v.to_le_bytes());
        }
    }

    fn push_tensor_info(buf: &mut Vec<u8>, name: &str, dims: &[u64], ggml_type: u32, offset: u64) {
        push_gguf_str(buf, name);
        buf.extend_from_slice(&(dims.len() as u32).to_le_bytes());
        for &d in dims {
            buf.extend_from_slice(&d.to_le_bytes());
        }
        buf.extend_from_slice(&ggml_type.to_le_bytes());
        buf.extend_from_slice(&offset.to_le_bytes());
    }

    fn build_synthetic_gguf(
        arch: &str,
        n_layer: u32,
        n_head: u32,
        n_head_kv: &[u32],
        n_embd: u32,
        key_length: Option<u32>,
        expert_count: Option<u32>,
        tensors: &[(&str, u64)],
    ) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"GGUF");
        buf.extend_from_slice(&3u32.to_le_bytes()); // version 3
        buf.extend_from_slice(&(tensors.len() as u64).to_le_bytes());

        let mut kv_count = 5u64;
        if key_length.is_some() {
            kv_count += 1;
        }
        if expert_count.is_some() {
            kv_count += 1;
        }
        buf.extend_from_slice(&kv_count.to_le_bytes());

        push_kv_str(&mut buf, "general.architecture", arch);
        push_kv_u32(&mut buf, &format!("{arch}.block_count"), n_layer);
        push_kv_u32(&mut buf, &format!("{arch}.attention.head_count"), n_head);
        if n_head_kv.len() == 1 {
            push_kv_u32(
                &mut buf,
                &format!("{arch}.attention.head_count_kv"),
                n_head_kv[0],
            );
        } else {
            push_kv_u32_array(
                &mut buf,
                &format!("{arch}.attention.head_count_kv"),
                n_head_kv,
            );
        }
        push_kv_u32(&mut buf, &format!("{arch}.embedding_length"), n_embd);
        if let Some(kl) = key_length {
            push_kv_u32(&mut buf, &format!("{arch}.attention.key_length"), kl);
        }
        if let Some(ec) = expert_count {
            push_kv_u32(&mut buf, &format!("{arch}.expert_count"), ec);
        }

        for &(name, offset) in tensors {
            push_tensor_info(&mut buf, name, &[1024, 1024], 2, offset);
        }
        buf
    }

    fn base_profile_input(model_path: String) -> ProfileInput {
        ProfileInput {
            slug: Some("teste".into()),
            name: "Teste".into(),
            role: ProfileRole::Principal,
            start_with_app: false,
            processing_mode: ProcessingMode::Gpu,
            executable_path: None,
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
            flash_attention: true,
            warmup: true,
            batch_size: None,
            ubatch_size: None,
            cache_type_k: Some(KvCacheType::F16),
            cache_type_v: Some(KvCacheType::F16),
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
            host: "127.0.0.1".into(),
            allow_network_exposure: false,
            port: 11435,
            extra_args: Vec::new(),
        }
    }

    fn write_temp_bytes_with_len(header: &[u8], total_len: u64) -> NamedTempFile {
        let mut f = NamedTempFile::new().expect("temp file");
        use std::io::Write;
        f.write_all(header).expect("write header");
        f.as_file().set_len(total_len).expect("set_len");
        f
    }

    #[test]
    fn gguf_parser_reads_synthetic_header_scalar_and_array_metadata() {
        let buf = build_synthetic_gguf("llama", 32, 32, &[8], 4096, Some(128), None, &[]);
        let meta = parse_gguf_header(&mut Cursor::new(&buf), Some(buf.len() as u64))
            .expect("valid synthetic gguf");
        assert_eq!(meta.architecture.as_deref(), Some("llama"));
        assert_eq!(meta.n_layer, Some(32));
        assert_eq!(meta.n_head, Some(32));
        assert_eq!(meta.n_head_kv, Some(8.0));
        assert_eq!(meta.head_dim_k, Some(128));
        assert_eq!(meta.n_embd, Some(4096));
        assert_eq!(meta.expert_count, None);

        let moe_buf = build_synthetic_gguf(
            "qwen3moe",
            48,
            32,
            &[4, 8, 4, 8],
            2048,
            None,
            Some(128),
            &[
                ("token_embd.weight", 0),
                ("blk.0.attn_q.weight", 100),
                ("blk.0.ffn_gate_exps.weight", 200),
                ("output.weight", 1000),
            ],
        );
        let moe_meta = parse_gguf_header(&mut Cursor::new(&moe_buf), Some(2000))
            .expect("valid synthetic moe gguf");
        assert_eq!(moe_meta.architecture.as_deref(), Some("qwen3moe"));
        assert_eq!(moe_meta.n_layer, Some(48));
        assert_eq!(moe_meta.n_head_kv, Some(6.0));
        assert_eq!(moe_meta.expert_count, Some(128));
        // non-expert: 0..100 (100) + 100..200 (100) + 1000..2000? Wait: last tensor at 1000 is non-expert (or excluded from ratio if unknown).
        // Between 0..1000: non-expert = 200, expert = 800 -> ratio ~0.20 (or with last tensor).
        let ratio = moe_meta.dense_weight_ratio.expect("dense ratio computed");
        assert!(ratio > 0.15 && ratio < 0.70, "unexpected ratio {ratio}");
    }

    #[test]
    fn gguf_parser_returns_none_for_non_gguf_and_missing_file() {
        let invalid = b"NOT_A_GGUF_FILE_1234567890";
        assert_eq!(
            parse_gguf_header(&mut Cursor::new(invalid), Some(invalid.len() as u64)),
            None
        );
        assert_eq!(
            read_gguf_metadata(Path::new("C:/nonexistent/path/model.gguf")),
            None
        );
    }

    #[test]
    fn kv_cache_calculation_covers_types_context_and_parallel_slots() {
        let meta = GgufMetadata {
            architecture: Some("llama".into()),
            n_layer: Some(32),
            n_head: Some(32),
            n_head_kv: Some(8.0),
            head_dim_k: Some(128),
            head_dim_v: Some(128),
            n_embd: Some(4096),
            expert_count: None,
            dense_weight_ratio: None,
        };
        // 32 * 8 * 128 = 32768 elems per K or V per token
        // ctx = 4096, slots = 1 -> 32768 * 4096 = 134_217_728 elems per K or V
        let f16_kv = estimate_kv_cache_bytes(
            Some(&meta),
            8 * GIB,
            4096,
            None,
            Some(KvCacheType::F16),
            Some(KvCacheType::F16),
        );
        // 134_217_728 * (2 + 2) = 536_870_912 bytes (512 MiB)
        assert_eq!(f16_kv, 512 * MIB);

        let bf16_kv = estimate_kv_cache_bytes(
            Some(&meta),
            8 * GIB,
            4096,
            None,
            Some(KvCacheType::Bf16),
            Some(KvCacheType::Bf16),
        );
        assert_eq!(bf16_kv, 512 * MIB);

        let q8_kv = estimate_kv_cache_bytes(
            Some(&meta),
            8 * GIB,
            4096,
            None,
            Some(KvCacheType::Q8_0),
            Some(KvCacheType::Q8_0),
        );
        // 134_217_728 * (1.0625 + 1.0625) = 285_212_672 bytes
        assert_eq!(q8_kv, 285_212_672);

        let q4_kv = estimate_kv_cache_bytes(
            Some(&meta),
            8 * GIB,
            4096,
            None,
            Some(KvCacheType::Q4_0),
            Some(KvCacheType::Q4_0),
        );
        // 134_217_728 * (0.5625 + 0.5625) = 150_994_944 bytes
        assert_eq!(q4_kv, 150_994_944);

        let parallel_4 = estimate_kv_cache_bytes(
            Some(&meta),
            8 * GIB,
            4096,
            Some(4),
            Some(KvCacheType::F16),
            Some(KvCacheType::F16),
        );
        assert_eq!(parallel_4, 4 * 512 * MIB);

        let ctx_8k = estimate_kv_cache_bytes(
            Some(&meta),
            8 * GIB,
            8192,
            None,
            Some(KvCacheType::F16),
            Some(KvCacheType::F16),
        );
        assert_eq!(ctx_8k, 2 * 512 * MIB);
    }

    #[test]
    fn kv_cache_fallback_for_non_gguf_file_scales_with_context() {
        let non_gguf = write_temp_bytes_with_len(b"INVALID_GGUF", 4 * MIB);
        let mut input = base_profile_input(non_gguf.path().to_string_lossy().into_owned());
        input.context_size = 4096;
        let est_4k = estimate_profile_memory(
            &input,
            Some(12 * GIB),
            64 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        assert_eq!(est_4k.vram_layers_bytes, 4 * MIB);
        assert!(est_4k.vram_kv_cache_bytes > 0);

        input.context_size = 8192;
        let est_8k = estimate_profile_memory(
            &input,
            Some(12 * GIB),
            64 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        assert_eq!(est_8k.vram_kv_cache_bytes, est_4k.vram_kv_cache_bytes * 2);
    }

    #[test]
    fn gpu_mode_places_model_draft_and_mmproj_according_to_mmproj_cpu() {
        let header = build_synthetic_gguf("gemma3", 32, 32, &[8], 4096, Some(128), None, &[]);
        let model = write_temp_bytes_with_len(&header, 6 * MIB);
        let draft = write_temp_bytes_with_len(b"GGUF", 1 * MIB);
        let mmproj = write_temp_bytes_with_len(b"GGUF", 2 * MIB);

        let mut input = base_profile_input(model.path().to_string_lossy().into_owned());
        input.draft_model_path = Some(draft.path().to_string_lossy().into_owned());
        input.mmproj_path = Some(mmproj.path().to_string_lossy().into_owned());
        input.mmproj_cpu = false;

        let est_gpu_mmproj = estimate_profile_memory(
            &input,
            Some(12 * GIB),
            64 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        assert_eq!(est_gpu_mmproj.vram_layers_bytes, (6 + 1 + 2) * MIB);
        assert_eq!(est_gpu_mmproj.ram_weights_bytes, 0);
        assert_eq!(est_gpu_mmproj.ram_total_bytes, 0);
        assert_eq!(
            est_gpu_mmproj.vram_overhead_bytes,
            DEFAULT_VRAM_OVERHEAD_BYTES
        );
        assert_eq!(
            est_gpu_mmproj.vram_total_bytes,
            est_gpu_mmproj.vram_layers_bytes
                + est_gpu_mmproj.vram_kv_cache_bytes
                + est_gpu_mmproj.vram_overhead_bytes
        );

        input.mmproj_cpu = true;
        let est_cpu_mmproj = estimate_profile_memory(
            &input,
            Some(12 * GIB),
            64 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        assert_eq!(est_cpu_mmproj.vram_layers_bytes, (6 + 1) * MIB);
        assert_eq!(est_cpu_mmproj.ram_weights_bytes, 2 * MIB);
        assert_eq!(est_cpu_mmproj.ram_total_bytes, 2 * MIB);
    }

    #[test]
    fn cpu_only_mode_uses_zero_vram_and_places_all_weights_and_kv_in_ram() {
        let header = build_synthetic_gguf("llama", 32, 32, &[8], 4096, Some(128), None, &[]);
        let model = write_temp_bytes_with_len(&header, 10 * MIB);
        let mmproj = write_temp_bytes_with_len(b"GGUF", 2 * MIB);

        let mut input = base_profile_input(model.path().to_string_lossy().into_owned());
        input.processing_mode = ProcessingMode::CpuOnly;
        input.mmproj_path = Some(mmproj.path().to_string_lossy().into_owned());

        let est = estimate_profile_memory(
            &input,
            None, // Even when VRAM unavailable, CpuOnly is Ok
            64 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        assert_eq!(est.vram_layers_bytes, 0);
        assert_eq!(est.vram_kv_cache_bytes, 0);
        assert_eq!(est.vram_overhead_bytes, 0);
        assert_eq!(est.vram_total_bytes, 0);
        assert_eq!(est.ram_weights_bytes, 12 * MIB);
        // ram_total_bytes includes weights + kv_cache (512 MiB) + overhead (350 MiB)
        assert_eq!(
            est.ram_total_bytes,
            12 * MIB + 512 * MIB + DEFAULT_VRAM_OVERHEAD_BYTES
        );
        assert_eq!(est.status, MemoryEstimateStatus::Ok);
    }

    #[test]
    fn hybrid_moe_mode_splits_dense_plus_moe_cache_to_vram_and_experts_to_ram() {
        let header =
            build_synthetic_gguf("qwen3moe", 48, 32, &[4], 2048, Some(128), Some(128), &[]);
        let model = write_temp_bytes_with_len(&header, 100 * MIB);

        let mut input = base_profile_input(model.path().to_string_lossy().into_owned());
        input.processing_mode = ProcessingMode::Hybrid;
        input.moe_cache_mib = Some(256);

        let est = estimate_profile_memory(
            &input,
            Some(12 * GIB),
            64 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        // Heuristic without tensor table: 20% dense (20 MiB) + 256 MiB moe_cache in VRAM; 80% experts (80 MiB) in RAM
        assert_eq!(est.vram_layers_bytes, (20 + 256) * MIB);
        assert_eq!(est.ram_weights_bytes, 80 * MIB);
        assert_eq!(est.ram_total_bytes, 80 * MIB);
        assert!(est.vram_kv_cache_bytes > 0);
        assert_eq!(est.vram_overhead_bytes, DEFAULT_VRAM_OVERHEAD_BYTES);
    }

    #[test]
    fn vram_policy_is_non_blocking_with_effective_reserve_and_unavailable_warning() {
        let header = build_synthetic_gguf("llama", 32, 32, &[8], 4096, Some(128), None, &[]);
        let model = write_temp_bytes_with_len(&header, 100 * MIB);
        let input = base_profile_input(model.path().to_string_lossy().into_owned());

        let base = estimate_profile_memory(
            &input,
            Some(20 * GIB),
            64 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        let expected_effective_reserve =
            MIN_VRAM_CONTEXT_RESERVE_BYTES - DEFAULT_VRAM_TOLERANCE_BYTES;
        assert_eq!(
            base.effective_vram_reserve_bytes,
            expected_effective_reserve
        );
        assert_eq!(base.status, MemoryEstimateStatus::Ok);
        assert_eq!(base.vram_deficit_bytes, 0);

        // Within tolerance (free = total + effective_reserve + 100 MiB, still < total + 2 GiB): OK
        let within_tolerance_free = base.vram_total_bytes + expected_effective_reserve + 100 * MIB;
        let ok_est = estimate_profile_memory(
            &input,
            Some(within_tolerance_free),
            64 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        assert_eq!(ok_est.status, MemoryEstimateStatus::Ok);
        assert_eq!(ok_est.vram_deficit_bytes, 0);

        // Below effective reserve (free = total + effective_reserve - 200 MiB): VramLowWarning
        let below_effective_free = base.vram_total_bytes + expected_effective_reserve - 200 * MIB;
        let low_est = estimate_profile_memory(
            &input,
            Some(below_effective_free),
            64 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        assert_eq!(low_est.status, MemoryEstimateStatus::VramLowWarning);
        assert_eq!(low_est.vram_deficit_bytes, 200 * MIB);
        assert!(low_est.message.as_deref().unwrap_or("").contains("aviso"));

        // NVML failure (vram_free_bytes = None): VramUnavailableWarning
        let unavail_est = estimate_profile_memory(
            &input,
            None,
            64 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        assert_eq!(
            unavail_est.status,
            MemoryEstimateStatus::VramUnavailableWarning
        );
        assert_eq!(unavail_est.vram_deficit_bytes, 0);
        assert!(unavail_est.message.is_some());
    }

    #[test]
    fn ram_insufficient_blocks_cpu_only_and_hybrid_modes() {
        let header = build_synthetic_gguf("llama", 32, 32, &[8], 4096, Some(128), None, &[]);
        let model = write_temp_bytes_with_len(&header, 100 * MIB);

        let mut cpu_input = base_profile_input(model.path().to_string_lossy().into_owned());
        cpu_input.processing_mode = ProcessingMode::CpuOnly;
        // ram_total_bytes = 100 + 512 + 350 = 962 MiB; pass free RAM = 500 MiB
        let cpu_est = estimate_profile_memory(
            &cpu_input,
            None,
            500 * MIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        assert_eq!(cpu_est.status, MemoryEstimateStatus::RamInsufficient);
        assert_eq!(
            cpu_est.ram_deficit_bytes,
            cpu_est.ram_total_bytes - 500 * MIB
        );
        let api_err = cpu_est
            .to_ram_insufficient_error()
            .expect("should produce ApiError");
        assert_eq!(api_err.code, ApiErrorCode::RamInsufficient);

        let mut hybrid_input = base_profile_input(model.path().to_string_lossy().into_owned());
        hybrid_input.processing_mode = ProcessingMode::Hybrid;
        hybrid_input.moe_cache_mib = Some(256);
        // Hybrid ram_total_bytes = 80 MiB; pass free RAM = 50 MiB
        let hybrid_est = estimate_profile_memory(
            &hybrid_input,
            Some(12 * GIB),
            50 * MIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        assert_eq!(hybrid_est.status, MemoryEstimateStatus::RamInsufficient);
        assert_eq!(hybrid_est.ram_deficit_bytes, 30 * MIB);
    }

    #[test]
    fn hybrid_mode_uses_tensor_dense_ratio_and_saved_profile_helper() {
        let header = build_synthetic_gguf(
            "qwen3moe",
            48,
            32,
            &[4],
            2048,
            Some(128),
            Some(128),
            &[
                ("token_embd.weight", 0),
                ("blk.0.attn_q.weight", 150),
                ("blk.0.ffn_gate_exps.weight", 300),
                ("output.weight", 1000),
            ],
        );
        let model = write_temp_bytes_with_len(&header, 100 * MIB);

        let mut input = base_profile_input(model.path().to_string_lossy().into_owned());
        input.processing_mode = ProcessingMode::Hybrid;
        input.moe_cache_mib = Some(100);

        let est = estimate_profile_memory(
            &input,
            Some(12 * GIB),
            64 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        // Tensor spans: 0..300 non-expert (300), 300..1000 expert (700) -> 30% dense (30 MiB) + 100 MiB moe_cache
        assert_eq!(est.vram_layers_bytes, 130 * MIB);
        assert_eq!(est.ram_weights_bytes, 70 * MIB);

        let saved = Profile::from_input("saved-1".into(), false, input, &[]);
        let saved_est = estimate_saved_profile_memory(
            &saved,
            Some(12 * GIB),
            64 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        assert_eq!(saved_est, est);
    }

    #[test]
    fn embedding_role_ignores_draft_model_in_estimate() {
        let header = build_synthetic_gguf("bert", 12, 12, &[12], 768, Some(64), None, &[]);
        let model = write_temp_bytes_with_len(&header, 50 * MIB);
        let draft = write_temp_bytes_with_len(b"GGUF", 10 * MIB);

        let mut input = base_profile_input(model.path().to_string_lossy().into_owned());
        input.role = ProfileRole::Embedding;
        input.draft_model_path = Some(draft.path().to_string_lossy().into_owned());

        let est = estimate_profile_memory(
            &input,
            Some(12 * GIB),
            64 * GIB,
            MIN_VRAM_CONTEXT_RESERVE_BYTES,
            DEFAULT_VRAM_TOLERANCE_BYTES,
        );
        assert_eq!(est.vram_layers_bytes, 50 * MIB);
    }
}
