import type { Meta, StoryObj } from '@storybook/angular-vite';
import { AppSettings, InstanceState, VramStatusResponse } from '../types/ipc';
import { GpuStatusBarComponent } from './gpu-status-bar.component';

const GIB = 1024 ** 3;
const MIB = 1024 ** 2;

const baseSettings: AppSettings = {
  schema_version: 2,
  global_executable_path: 'C:\\tools\\llama.cpp\\llama-server.exe',
  autostart_enabled: false,
  minimize_to_tray_on_close: true,
  vram_context_reserve_bytes: 2 * GIB,
  vram_tolerance_bytes: 512 * MIB,
  startup_timeout_secs: 90,
  max_shell_log_bytes: 10 * MIB,
  max_rotated_files: 5,
  local_api_enabled: true,
  local_api_port: 11430,
};

function makeInstance(overrides: Partial<InstanceState>): InstanceState {
  return {
    profile_id: 'default',
    profile_name: 'Gemma 4 Principal',
    role: 'principal',
    slug: 'gemma-4-principal',
    processing_mode: 'gpu',
    port: 11435,
    context_size: 32768,
    status: 'active',
    activated_at_utc: '2026-12-12T01:00:00Z',
    activated_at_epoch_ms: 1797037200000,
    restart_attempt: 0,
    max_restart_attempts: 5,
    last_exit_code: null,
    last_error: null,
    pid: 18420,
    model_size_bytes: Math.round(7.4 * GIB),
    vram_snapshot: null,
    reattached: false,
    auto_restart_paused: false,
    telemetry: null,
    memory_warning: null,
    external_port_owner: null,
    ram_used_bytes: Math.round(1.1 * GIB),
    vram_used_bytes: Math.round(7.8 * GIB),
    ...overrides,
  };
}

const multiInstanceVram: VramStatusResponse = {
  vram: {
    gpu_name: 'NVIDIA GeForce RTX 3060',
    total_bytes: 12 * GIB,
    used_bytes: Math.round(9.4 * GIB),
    free_bytes: Math.round(2.6 * GIB),
    gpu_temperature_c: 64,
    driver_version: '566.14',
  },
  vram_error: null,
  host_stats: {
    sys_ram_used_bytes: Math.round(22.4 * GIB),
    sys_ram_free_bytes: Math.round(41.6 * GIB),
    sys_ram_total_bytes: 64 * GIB,
    cpu_logical_cores: 16,
  },
  instance_memory: [
    {
      profile_id: 'default',
      profile_name: 'Gemma 4 Principal',
      port: 11435,
      pid: 18420,
      vram_bytes: Math.round(7.6 * GIB),
      ram_bytes: Math.round(1.4 * GIB),
    },
    {
      profile_id: 'julia-1',
      profile_name: 'Julia-1',
      port: 11436,
      pid: 19210,
      vram_bytes: 0,
      ram_bytes: Math.round(5.2 * GIB),
    },
    {
      profile_id: 'embed-v5',
      profile_name: 'Embedding v5-nano',
      port: 11437,
      pid: 20104,
      vram_bytes: Math.round(0.9 * GIB),
      ram_bytes: Math.round(0.6 * GIB),
    },
  ],
};

const multiInstances: InstanceState[] = [
  makeInstance({
    profile_id: 'default',
    profile_name: 'Gemma 4 Principal',
    role: 'principal',
    processing_mode: 'gpu',
    port: 11435,
    pid: 18420,
    status: 'active',
  }),
  makeInstance({
    profile_id: 'julia-1',
    profile_name: 'Julia-1',
    role: 'auxiliary',
    slug: 'julia-1',
    processing_mode: 'cpu_only',
    port: 11436,
    pid: 19210,
    status: 'active',
  }),
  makeInstance({
    profile_id: 'embed-v5',
    profile_name: 'Embedding v5-nano',
    role: 'embedding',
    slug: 'embedding-v5-nano',
    processing_mode: 'gpu',
    port: 11437,
    pid: 20104,
    status: 'restarting',
  }),
];

const meta: Meta<GpuStatusBarComponent> = {
  title: 'Screens/GpuStatusBar',
  component: GpuStatusBarComponent,
  tags: ['autodocs'],
  args: {
    vramStatus: multiInstanceVram,
    instances: multiInstances,
    settings: baseSettings,
  },
};

export default meta;
type Story = StoryObj<GpuStatusBarComponent>;

export const MultiInstanceActive: Story = {};

export const Idle: Story = {
  args: {
    vramStatus: {
      vram: {
        gpu_name: 'NVIDIA GeForce RTX 3060',
        total_bytes: 12 * GIB,
        used_bytes: Math.round(0.9 * GIB),
        free_bytes: Math.round(11.1 * GIB),
        gpu_temperature_c: 41,
        driver_version: '566.14',
      },
      vram_error: null,
      host_stats: {
        sys_ram_used_bytes: Math.round(12.2 * GIB),
        sys_ram_free_bytes: Math.round(51.8 * GIB),
        sys_ram_total_bytes: 64 * GIB,
        cpu_logical_cores: 16,
      },
      instance_memory: [],
    },
    instances: [],
    settings: baseSettings,
  },
};

export const LowVramWarning: Story = {
  args: {
    vramStatus: {
      vram: {
        gpu_name: 'NVIDIA GeForce RTX 3060',
        total_bytes: 12 * GIB,
        used_bytes: Math.round(10.8 * GIB),
        free_bytes: Math.round(1.2 * GIB),
        gpu_temperature_c: 82,
        driver_version: '566.14',
      },
      vram_error: null,
      host_stats: {
        sys_ram_used_bytes: Math.round(38.0 * GIB),
        sys_ram_free_bytes: Math.round(26.0 * GIB),
        sys_ram_total_bytes: 64 * GIB,
        cpu_logical_cores: 16,
      },
      instance_memory: [
        {
          profile_id: 'qwen-hybrid',
          profile_name: 'Qwen 3.6 Híbrido',
          port: 11435,
          pid: 22410,
          vram_bytes: Math.round(9.8 * GIB),
          ram_bytes: Math.round(18.5 * GIB),
        },
      ],
    },
    instances: [
      makeInstance({
        profile_id: 'qwen-hybrid',
        profile_name: 'Qwen 3.6 Híbrido',
        slug: 'qwen-36-hibrido',
        processing_mode: 'hybrid',
        port: 11435,
        pid: 22410,
        status: 'active',
      }),
    ],
    settings: baseSettings,
  },
};

export const VramUnavailable: Story = {
  args: {
    vramStatus: {
      vram: null,
      vram_error: 'NVML indisponível neste host. Perfis GPU/Híbrido exibem aviso (não bloqueia).',
      host_stats: {
        sys_ram_used_bytes: Math.round(19.6 * GIB),
        sys_ram_free_bytes: Math.round(44.4 * GIB),
        sys_ram_total_bytes: 64 * GIB,
        cpu_logical_cores: 16,
      },
      instance_memory: [
        {
          profile_id: 'julia-1',
          profile_name: 'Julia-1',
          port: 11436,
          pid: 19210,
          vram_bytes: 0,
          ram_bytes: Math.round(5.4 * GIB),
        },
      ],
    },
    instances: [
      makeInstance({
        profile_id: 'julia-1',
        profile_name: 'Julia-1',
        role: 'auxiliary',
        slug: 'julia-1',
        processing_mode: 'cpu_only',
        port: 11436,
        pid: 19210,
        status: 'active',
      }),
    ],
    settings: baseSettings,
  },
};
