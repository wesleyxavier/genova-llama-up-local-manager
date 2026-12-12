import { computed, signal } from '@angular/core';
import type { Meta, StoryObj } from '@storybook/angular-vite';
import { moduleMetadata } from '@storybook/angular-vite';
import { InstancesStore, sortInstancesByRole } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import {
  ApiError,
  AppAlert,
  AppSettings,
  InstanceState,
  Profile,
  VramStatusResponse,
} from '../types/ipc';
import { InstancePanelComponent } from './instance-panel.component';

const GIB = 1024 ** 3;
const MIB = 1024 ** 2;

interface InstancePanelStoryArgs {
  profiles: Profile[];
  instances: InstanceState[];
  vramStatus: VramStatusResponse | null;
  settings: AppSettings;
  alerts: AppAlert[];
  actionError: ApiError | null;
}

const DEFAULT_SETTINGS: AppSettings = {
  schema_version: 2,
  global_executable_path: 'C:\\llama.cpp\\build\\bin\\Release\\llama-server.exe',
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

function makeProfile(overrides: Partial<Profile>): Profile {
  const id = overrides.id ?? 'default';
  return {
    id,
    slug: id,
    name: 'Gemma 4 Principal',
    is_default: id === 'default',
    role: 'principal',
    start_with_app: true,
    processing_mode: 'gpu',
    executable_path: null,
    model_path: 'C:\\Models\\gemma-4-12b-q4_k_m.gguf',
    alias: 'gemma-4',
    moe_cache_mib: null,
    draft_model_path: null,
    draft_ngl: null,
    spec_type: null,
    spec_draft_n_max: null,
    mmproj_path: null,
    mmproj_cpu: false,
    context_size: 32768,
    parallel: 2,
    fit: 'on',
    flash_attention: true,
    warmup: true,
    batch_size: 2048,
    ubatch_size: 512,
    cache_type_k: 'q8_0',
    cache_type_v: 'q8_0',
    reasoning_budget: null,
    reasoning_preserve: null,
    temp: 0.7,
    top_p: 0.9,
    top_k: 40,
    threads: 8,
    seed: null,
    jinja: true,
    load_mode: 'mmap',
    pooling: null,
    host: '127.0.0.1',
    allow_network_exposure: false,
    port: 11435,
    extra_args: [],
    created_at_utc: '2026-12-01T10:00:00Z',
    updated_at_utc: '2026-12-10T14:30:00Z',
    ...overrides,
  };
}

function makeInstance(overrides: Partial<InstanceState>): InstanceState {
  const id = overrides.profile_id ?? 'default';
  return {
    profile_id: id,
    profile_name: 'Gemma 4 Principal',
    role: 'principal',
    slug: id,
    processing_mode: 'gpu',
    port: 11435,
    context_size: 32768,
    status: 'stopped',
    activated_at_utc: null,
    activated_at_epoch_ms: null,
    restart_attempt: 0,
    max_restart_attempts: 5,
    last_exit_code: null,
    last_error: null,
    pid: null,
    model_size_bytes: Math.round(7.4 * GIB),
    vram_snapshot: null,
    reattached: false,
    auto_restart_paused: false,
    telemetry: null,
    memory_warning: null,
    external_port_owner: null,
    ram_used_bytes: null,
    vram_used_bytes: null,
    ...overrides,
  };
}

const DEFAULT_VRAM_STATUS: VramStatusResponse = {
  vram: {
    gpu_name: 'NVIDIA GeForce RTX 3060',
    total_bytes: 12 * GIB,
    used_bytes: Math.round(9.2 * GIB),
    free_bytes: Math.round(2.8 * GIB),
    gpu_temperature_c: 62,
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
      vram_bytes: Math.round(7.8 * GIB),
      ram_bytes: Math.round(1.1 * GIB),
    },
  ],
};

const ALL_PROFILES: Profile[] = [
  makeProfile({
    id: 'default',
    name: 'Gemma 4 Principal',
    role: 'principal',
    port: 11435,
    model_path: 'C:\\Models\\gemma-4-12b-q4_k_m.gguf',
  }),
  makeProfile({
    id: 'embed-v5',
    name: 'Nomic Embed v1.5',
    role: 'embedding',
    port: 11437,
    context_size: 8192,
    model_path: 'C:\\Models\\nomic-embed-text-v1.5.f16.gguf',
  }),
  makeProfile({
    id: 'aux-restarting',
    name: 'Qwen 2.5 Coder 7B',
    role: 'auxiliary',
    port: 11436,
    context_size: 16384,
    model_path: 'C:\\Models\\qwen2.5-coder-7b-instruct-q4_k_m.gguf',
  }),
  makeProfile({
    id: 'aux-error',
    name: 'Llama 3.1 8B',
    role: 'auxiliary',
    port: 11438,
    context_size: 16384,
    model_path: 'C:\\Models\\llama-3.1-8b-instruct-q5_k_m.gguf',
  }),
  makeProfile({
    id: 'aux-port-busy',
    name: 'DeepSeek R1 Distill',
    role: 'auxiliary',
    port: 11439,
    context_size: 8192,
    model_path: 'C:\\Models\\deepseek-r1-distill-7b-q4_k_m.gguf',
  }),
  makeProfile({
    id: 'aux-stopping',
    name: 'Mistral 7B CPU',
    role: 'auxiliary',
    processing_mode: 'cpu_only',
    port: 11441,
    context_size: 8192,
    model_path: 'C:\\Models\\mistral-7b-v0.3-q4_k_m.gguf',
  }),
  makeProfile({
    id: 'aux-stopped',
    name: 'Phi-4 Mini Aux',
    role: 'auxiliary',
    port: 11442,
    context_size: 4096,
    model_path: 'C:\\Models\\phi-4-mini-instruct-q4_k_m.gguf',
  }),
];

const ALL_STATES_INSTANCES: InstanceState[] = [
  makeInstance({
    profile_id: 'default',
    profile_name: 'Gemma 4 Principal',
    role: 'principal',
    port: 11435,
    status: 'active',
    pid: 18420,
    activated_at_utc: '2026-12-12T01:05:00Z',
    activated_at_epoch_ms: Date.now() - 18 * 60 * 1000,
    vram_used_bytes: Math.round(7.8 * GIB),
    ram_used_bytes: Math.round(1.1 * GIB),
    telemetry: {
      tokens_per_sec: 46.8,
      ttft_ms: 142,
      slots_active: 1,
      slots_total: 2,
      kv_cache_ratio: 0.34,
    },
  }),
  makeInstance({
    profile_id: 'embed-v5',
    profile_name: 'Nomic Embed v1.5',
    role: 'embedding',
    port: 11437,
    context_size: 8192,
    model_size_bytes: Math.round(0.6 * GIB),
    status: 'starting',
    pid: 20104,
  }),
  makeInstance({
    profile_id: 'aux-restarting',
    profile_name: 'Qwen 2.5 Coder 7B',
    role: 'auxiliary',
    port: 11436,
    context_size: 16384,
    model_size_bytes: Math.round(4.6 * GIB),
    status: 'restarting',
    restart_attempt: 2,
    max_restart_attempts: 5,
    last_exit_code: 137,
    memory_warning: 'VRAM livre (2,8 GB) próxima do limite após reserva de 2,0 GB.',
  }),
  makeInstance({
    profile_id: 'aux-error',
    profile_name: 'Llama 3.1 8B',
    role: 'auxiliary',
    port: 11438,
    context_size: 16384,
    model_size_bytes: Math.round(5.4 * GIB),
    status: 'error',
    restart_attempt: 5,
    max_restart_attempts: 5,
    last_exit_code: 1,
    last_error: 'CUDA out of memory ao alocar buffer de KV Cache.',
  }),
  makeInstance({
    profile_id: 'aux-port-busy',
    profile_name: 'DeepSeek R1 Distill',
    role: 'auxiliary',
    port: 11439,
    context_size: 8192,
    model_size_bytes: Math.round(4.2 * GIB),
    status: 'stopped',
    external_port_owner: {
      port: 11439,
      pid: 9812,
      process_name: 'ollama.exe',
      is_managed: false,
    },
  }),
  makeInstance({
    profile_id: 'aux-stopping',
    profile_name: 'Mistral 7B CPU',
    role: 'auxiliary',
    processing_mode: 'cpu_only',
    port: 11441,
    context_size: 8192,
    model_size_bytes: Math.round(4.1 * GIB),
    status: 'stopping',
    pid: 22015,
  }),
  makeInstance({
    profile_id: 'aux-stopped',
    profile_name: 'Phi-4 Mini Aux',
    role: 'auxiliary',
    port: 11442,
    context_size: 4096,
    model_size_bytes: Math.round(2.3 * GIB),
    status: 'stopped',
  }),
];

function createMockProviders(args: InstancePanelStoryArgs) {
  const profiles = signal<Profile[]>(args.profiles);
  const instances = signal<InstanceState[]>(args.instances);
  const sortedInstances = computed(() => sortInstancesByRole(instances()));
  const vramStatus = signal<VramStatusResponse | null>(args.vramStatus);
  const settings = signal<AppSettings | null>(args.settings);
  const alerts = signal<AppAlert[]>(args.alerts);
  const unacknowledgedAlerts = computed(() => alerts().filter((a) => !a.acknowledged));
  const actionError = signal<ApiError | null>(args.actionError);
  const activeTab = signal<'instances' | 'profiles' | 'shell' | 'settings'>('instances');
  const selectedProfileId = signal<string>(args.profiles[0]?.id ?? 'default');
  const selectedShellProfileId = signal<string>(args.profiles[0]?.id ?? 'default');
  const toastMessage = signal<string | null>(null);

  const mockStore: Partial<InstancesStore> = {
    profiles,
    instances,
    sortedInstances,
    vramStatus,
    settings,
    alerts,
    unacknowledgedAlerts,
    actionError,
    activeTab,
    selectedProfileId,
    selectedShellProfileId,
    toastMessage,
    activeInstancesCount: computed(
      () => instances().filter((i) => i.status === 'active').length,
    ),
    reloadAll: async () => undefined,
    startInstance: async () => undefined,
    stopInstance: async () => undefined,
    restartInstance: async () => undefined,
    eraseKvCache: async () => undefined,
    openShellFor: (id: string) => {
      selectedShellProfileId.set(id);
      activeTab.set('shell');
    },
    openProfileEditor: (id: string) => {
      selectedProfileId.set(id);
      activeTab.set('profiles');
    },
    suggestNextPort: async () => 11450,
    duplicateProfile: async () => null,
    showToast: (msg: string) => toastMessage.set(msg),
    handleError: (err: unknown) => {
      actionError.set({
        code: 'STORAGE_ERROR',
        message: String(err),
      });
    },
    acknowledgeAlert: async (alertId: string) => {
      alerts.update((list) =>
        list.map((a) => (a.id === alertId ? { ...a, acknowledged: true } : a)),
      );
    },
  };

  const fallbackInstance = args.instances[0] ?? makeInstance({});

  const mockApi: Partial<TauriClientService> = {
    testInstanceHealth: async () => ({
      healthy: true,
      http_status: 200,
      raw_status: 'ok',
      latency_ms: 14,
    }),
    skipRestartBackoff: async () => fallbackInstance,
    toggleAutoRestartPause: async () => fallbackInstance,
    clearInstanceError: async () => fallbackInstance,
  };

  return [
    { provide: InstancesStore, useValue: mockStore },
    { provide: TauriClientService, useValue: mockApi },
  ];
}

const meta: Meta<InstancePanelStoryArgs> = {
  title: 'Screens/InstancePanel',
  component: InstancePanelComponent,
  tags: ['autodocs'],
  parameters: {
    layout: 'fullscreen',
  },
  decorators: [
    (storyFn, context) => {
      const story = storyFn();
      const args = context.args as InstancePanelStoryArgs;
      return {
        ...story,
        moduleMetadata: {
          ...story.moduleMetadata,
          providers: createMockProviders(args),
        },
        template: `
          <div class="min-h-screen bg-[var(--lsm-bg)] p-6">
            <app-instance-panel />
          </div>
        `,
      };
    },
    moduleMetadata({
      imports: [InstancePanelComponent],
    }),
  ],
  args: {
    profiles: ALL_PROFILES,
    instances: ALL_STATES_INSTANCES,
    vramStatus: DEFAULT_VRAM_STATUS,
    settings: DEFAULT_SETTINGS,
    alerts: [],
    actionError: null,
  },
};

export default meta;
type Story = StoryObj<InstancePanelStoryArgs>;

export const AllSevenStates: Story = {};

export const ActiveWithLowVramWarning: Story = {
  args: {
    profiles: ALL_PROFILES.slice(0, 3),
    instances: [
      makeInstance({
        ...ALL_STATES_INSTANCES[0],
        memory_warning:
          'VRAM livre após alocação ficará abaixo da reserva configurada (1,4 GB < 2,0 GB).',
      }),
      makeInstance({
        ...ALL_STATES_INSTANCES[1],
        status: 'active',
        pid: 20104,
        activated_at_utc: '2026-12-12T01:12:00Z',
        activated_at_epoch_ms: Date.now() - 6 * 60 * 1000,
      }),
      makeInstance(ALL_STATES_INSTANCES[6]),
    ],
    actionError: {
      code: 'VRAM_INSUFFICIENT',
      message:
        'VRAM insuficiente para iniciar "Llama 3.1 8B": livre 2,8 GB, necessário 5,4 GB + reserva de 2,0 GB.',
    },
  },
};

export const EmptyState: Story = {
  args: {
    profiles: [],
    instances: [],
    vramStatus: {
      ...DEFAULT_VRAM_STATUS,
      instance_memory: [],
    },
  },
};
