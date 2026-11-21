export type ProcessingMode = 'gpu' | 'cpu_only';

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
  | 'STORAGE_ERROR';

export interface ApiError {
  code: ApiErrorCode;
  field?: string;
  message: string;
  details?: Record<string, unknown>;
}

export interface Profile {
  id: string;
  name: string;
  is_default: boolean;
  processing_mode: ProcessingMode;
  executable_path: string;
  model_path: string;
  context_size: number;
  threads: number | null;
  flash_attention: boolean;
  host: string;
  allow_network_exposure: boolean;
  port: number;
  extra_args: string[];
  created_at_utc: string;
  updated_at_utc: string;
}

export interface ProfileInput {
  name: string;
  processing_mode: ProcessingMode;
  executable_path: string;
  model_path: string;
  context_size: number;
  threads: number | null;
  flash_attention: boolean;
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
  sys_ram_total_bytes: number;
  cpu_logical_cores: number;
}

export interface VramStatusResponse {
  vram: VramSnapshot | null;
  vram_error: string | null;
  host_stats: HostSystemStats;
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
  processing_mode: ProcessingMode;
  port: number;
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
  autostart_enabled: boolean;
  minimize_to_tray_on_close: boolean;
  max_shell_log_bytes: number;
  max_rotated_files: number;
  startup_timeout_secs: number;
  vram_context_reserve_bytes: number;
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
