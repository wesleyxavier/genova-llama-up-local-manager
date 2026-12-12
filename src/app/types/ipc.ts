export type ProfileRole = 'principal' | 'auxiliary' | 'embedding';

export type ProcessingMode = 'gpu' | 'cpu_only' | 'hybrid';

export type KvCacheType = 'f16' | 'bf16' | 'q8_0' | 'q4_0';

export type FitMode = 'on' | 'off';

export type LoadMode = 'auto' | 'mmap' | 'none';

export type PoolingType = 'none' | 'mean' | 'cls' | 'last' | 'rank';

export type MemoryEstimateStatus =
  | 'ok'
  | 'vram_low_warning'
  | 'vram_unavailable_warning'
  | 'ram_insufficient';

export type InstanceStatus =
  | 'stopped'
  | 'starting'
  | 'active'
  | 'restarting'
  | 'error'
  | 'stopping';

export type ShellStream = 'stdout' | 'stderr' | 'system';
export type LogLevel = 'info' | 'warn' | 'error' | 'debug';
export type ErrorCategory =
  | 'context_limit_exceeded'
  | 'out_of_memory'
  | 'model_load_failed'
  | 'port_in_use'
  | 'process_exited';

export type AlertKind =
  | 'context_limit_exceeded'
  | 'restart_exhausted'
  | 'vram_blocked'
  | 'error';

export type ApiErrorCode =
  | 'VALIDATION_ERROR'
  | 'PROFILE_NOT_FOUND'
  | 'DEFAULT_PROFILE_PROTECTED'
  | 'DUPLICATE_PROFILE_NAME'
  | 'INSTANCE_ALREADY_ACTIVE'
  | 'DUPLICATE_ACTIVE_CONFIG'
  | 'PORT_IN_USE'
  | 'VRAM_READ_FAILED'
  | 'VRAM_INSUFFICIENT'
  | 'FILE_NOT_FOUND'
  | 'PROCESS_SPAWN_FAILED'
  | 'STORAGE_ERROR'
  | 'PORT_IN_USE_EXTERNAL'
  | 'RAM_INSUFFICIENT'
  | 'PRINCIPAL_ALREADY_ACTIVE'
  | 'LOCAL_API_BIND_FAILED';

export interface ApiError {
  code: ApiErrorCode;
  field?: string;
  message: string;
  details?: Record<string, unknown>;
}

export interface Profile {
  id: string;
  slug: string;
  name: string;
  is_default: boolean;
  role: ProfileRole;
  start_with_app: boolean;
  processing_mode: ProcessingMode;
  executable_path: string | null;
  model_path: string;
  alias: string | null;
  moe_cache_mib: number | null;
  draft_model_path: string | null;
  draft_ngl: number | null;
  spec_type: string | null;
  spec_draft_n_max: number | null;
  mmproj_path: string | null;
  mmproj_cpu: boolean;
  context_size: number;
  parallel: number | null;
  fit: FitMode | null;
  flash_attention: boolean;
  warmup: boolean;
  batch_size: number | null;
  ubatch_size: number | null;
  cache_type_k: KvCacheType | null;
  cache_type_v: KvCacheType | null;
  reasoning_budget: number | null;
  reasoning_preserve: boolean | null;
  temp: number | null;
  top_p: number | null;
  top_k: number | null;
  threads: number | null;
  seed: number | null;
  jinja: boolean;
  load_mode: LoadMode | null;
  pooling: PoolingType | null;
  host: string;
  allow_network_exposure: boolean;
  port: number;
  extra_args: string[];
  created_at_utc: string;
  updated_at_utc: string;
}

export interface ProfileInput {
  slug?: string | null;
  name: string;
  role: ProfileRole;
  start_with_app: boolean;
  processing_mode: ProcessingMode;
  executable_path: string | null;
  model_path: string;
  alias: string | null;
  moe_cache_mib: number | null;
  draft_model_path: string | null;
  draft_ngl: number | null;
  spec_type: string | null;
  spec_draft_n_max: number | null;
  mmproj_path: string | null;
  mmproj_cpu: boolean;
  context_size: number;
  parallel: number | null;
  fit: FitMode | null;
  flash_attention: boolean;
  warmup: boolean;
  batch_size: number | null;
  ubatch_size: number | null;
  cache_type_k: KvCacheType | null;
  cache_type_v: KvCacheType | null;
  reasoning_budget: number | null;
  reasoning_preserve: boolean | null;
  temp: number | null;
  top_p: number | null;
  top_k: number | null;
  threads: number | null;
  seed: number | null;
  jinja: boolean;
  load_mode: LoadMode | null;
  pooling: PoolingType | null;
  host: string;
  allow_network_exposure: boolean;
  port: number;
  extra_args: string[];
}

export interface CommandPreview {
  executable: string;
  args: string[];
  display_line: string;
}

export interface VramSnapshot {
  gpu_name: string;
  total_bytes: number;
  used_bytes: number;
  free_bytes: number;
  gpu_temperature_c: number | null;
  driver_version: string | null;
}

export interface HostSystemStats {
  sys_ram_used_bytes: number;
  sys_ram_free_bytes: number;
  sys_ram_total_bytes: number;
  cpu_logical_cores: number;
}

export interface InstanceMemoryUsage {
  profile_id: string;
  profile_name: string;
  port: number;
  pid: number | null;
  vram_bytes: number;
  ram_bytes: number;
}

export interface VramStatusResponse {
  vram: VramSnapshot | null;
  vram_error: string | null;
  host_stats: HostSystemStats;
  instance_memory: InstanceMemoryUsage[];
}

export type VramUpdatedPayload = VramStatusResponse;

export interface MemoryEstimate {
  vram_layers_bytes: number;
  vram_kv_cache_bytes: number;
  vram_overhead_bytes: number;
  vram_total_bytes: number;
  ram_weights_bytes: number;
  ram_total_bytes: number;
  vram_free_bytes: number | null;
  ram_free_bytes: number;
  effective_vram_reserve_bytes: number;
  vram_deficit_bytes: number;
  ram_deficit_bytes: number;
  status: MemoryEstimateStatus;
  message: string | null;
}

export interface PortOwnerInfo {
  port: number;
  pid: number;
  process_name: string;
  is_managed: boolean;
}

export interface InstanceTelemetry {
  tokens_per_sec: number;
  ttft_ms: number | null;
  slots_active: number;
  slots_total: number;
  kv_cache_ratio: number;
}

export interface InstanceState {
  profile_id: string;
  profile_name: string;
  role: ProfileRole;
  slug: string;
  processing_mode: ProcessingMode;
  port: number;
  context_size: number;
  status: InstanceStatus;
  activated_at_utc: string | null;
  activated_at_epoch_ms: number | null;
  restart_attempt: number;
  max_restart_attempts: number;
  last_exit_code: number | null;
  last_error: string | null;
  pid: number | null;
  model_size_bytes: number | null;
  vram_snapshot: VramSnapshot | null;
  reattached: boolean;
  auto_restart_paused: boolean;
  telemetry: InstanceTelemetry | null;
  memory_warning: string | null;
  external_port_owner: PortOwnerInfo | null;
  ram_used_bytes: number | null;
  vram_used_bytes: number | null;
}

export interface HealthCheckResult {
  healthy: boolean;
  http_status: number | null;
  raw_status: string;
  latency_ms: number;
}

export interface EraseSlotResult {
  id_slot: number;
  n_erased: number;
}

export interface ShellLine {
  seq: number;
  profile_id: string;
  timestamp_utc: string;
  stream: ShellStream;
  level: LogLevel;
  text: string;
  error_category?: ErrorCategory;
}

export interface AppAlert {
  id: string;
  kind: AlertKind;
  profile_id: string;
  profile_name: string;
  port: number;
  timestamp_utc: string;
  title: string;
  message: string;
  guidance?: string;
  suggested_context_size?: number;
  acknowledged: boolean;
}

export interface AppSettings {
  schema_version: number;
  global_executable_path: string;
  autostart_enabled: boolean;
  minimize_to_tray_on_close: boolean;
  vram_context_reserve_bytes: number;
  vram_tolerance_bytes: number;
  startup_timeout_secs: number;
  max_shell_log_bytes: number;
  max_rotated_files: number;
  local_api_enabled: boolean;
  local_api_port: number;
}

export interface OrphanInstanceInfo {
  profile_id: string;
  profile_name: string;
  pid: number;
  port: number;
  started_at_utc: string;
  healthy: boolean;
}

export interface CleanLogsResult {
  deleted_files: number;
  freed_bytes: number;
}

export interface AppBuildInfo {
  app_version: string;
  tauri_version: string;
  data_dir: string;
  config_warning: string | null;
}
