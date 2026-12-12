import { signal } from '@angular/core';
import type { Meta, StoryObj } from '@storybook/angular-vite';
import { moduleMetadata } from '@storybook/angular-vite';
import { InstancesStore, NavTab } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import {
  ApiError,
  AppSettings,
  CommandPreview,
  InstanceState,
  MemoryEstimate,
  Profile,
  ProfileInput,
  ProfileRole,
} from '../types/ipc';
import { ProfilesViewComponent } from './profiles-view.component';

interface ProfilesStoryArgs {
  profiles: Profile[];
  selectedProfileId: string;
  instances: InstanceState[];
  memoryEstimate: MemoryEstimate | null;
  actionError: ApiError | null;
}

const GIB = 1024 ** 3;
const MIB = 1024 ** 2;

const DEFAULT_SETTINGS: AppSettings = {
  schema_version: 2,
  global_executable_path: 'C:\\llama.cpp\\build\\bin\\Release\\llama-server.exe',
  autostart_enabled: false,
  minimize_to_tray_on_close: true,
  vram_context_reserve_bytes: 2 * GIB,
  vram_tolerance_bytes: 500 * MIB,
  startup_timeout_secs: 120,
  max_shell_log_bytes: 10 * MIB,
  max_rotated_files: 5,
  local_api_enabled: false,
  local_api_port: 11440,
};

const PRINCIPAL_PROFILE: Profile = {
  id: 'default',
  slug: 'perfil-padrao',
  name: 'Perfil Padrão',
  is_default: true,
  role: 'principal',
  start_with_app: false,
  processing_mode: 'gpu',
  executable_path: null,
  model_path: 'D:\\models\\Qwen2.5-Coder-7B-Instruct-Q4_K_M.gguf',
  alias: 'qwen-coder',
  moe_cache_mib: null,
  draft_model_path: null,
  draft_ngl: null,
  spec_type: null,
  spec_draft_n_max: null,
  mmproj_path: null,
  mmproj_cpu: false,
  context_size: 16384,
  parallel: 1,
  fit: 'on',
  flash_attention: true,
  warmup: true,
  batch_size: 2048,
  ubatch_size: 512,
  cache_type_k: 'q8_0',
  cache_type_v: 'q8_0',
  reasoning_budget: null,
  reasoning_preserve: null,
  temp: 0.2,
  top_p: 0.9,
  top_k: 40,
  threads: null,
  seed: null,
  jinja: true,
  load_mode: 'mmap',
  pooling: null,
  host: '127.0.0.1',
  allow_network_exposure: false,
  port: 11435,
  extra_args: [],
  created_at_utc: '2026-12-01T10:00:00Z',
  updated_at_utc: '2026-12-01T10:00:00Z',
};

const HYBRID_PROFILE: Profile = {
  ...PRINCIPAL_PROFILE,
  id: 'prof-gemma-hybrid',
  slug: 'gemma-27b-hibrido',
  name: 'Gemma 3 27B Híbrido',
  is_default: false,
  role: 'principal',
  processing_mode: 'hybrid',
  model_path: 'D:\\models\\gemma-3-27b-it-Q4_K_M.gguf',
  alias: 'gemma',
  moe_cache_mib: 4864,
  context_size: 65536,
  port: 11435,
};

const EMBEDDING_PROFILE: Profile = {
  ...PRINCIPAL_PROFILE,
  id: 'prof-embed',
  slug: 'nomic-embed',
  name: 'Nomic Embed CPU',
  is_default: false,
  role: 'embedding',
  start_with_app: true,
  processing_mode: 'cpu_only',
  model_path: 'D:\\models\\nomic-embed-text-v1.5.Q8_0.gguf',
  alias: 'embed',
  context_size: 8192,
  flash_attention: false,
  batch_size: 512,
  ubatch_size: 512,
  cache_type_k: null,
  cache_type_v: null,
  temp: null,
  top_p: null,
  top_k: null,
  jinja: false,
  pooling: 'mean',
  port: 11437,
};

const ESTIMATE_OK: MemoryEstimate = {
  vram_layers_bytes: 4.8 * GIB,
  vram_kv_cache_bytes: 1.4 * GIB,
  vram_overhead_bytes: 350 * MIB,
  vram_total_bytes: 6.55 * GIB,
  ram_weights_bytes: 0,
  ram_total_bytes: 0,
  vram_free_bytes: 20.5 * GIB,
  ram_free_bytes: 42 * GIB,
  effective_vram_reserve_bytes: 1.5 * GIB,
  vram_deficit_bytes: 0,
  ram_deficit_bytes: 0,
  status: 'ok',
  message: null,
};

const ESTIMATE_LOW_VRAM: MemoryEstimate = {
  vram_layers_bytes: 9.2 * GIB,
  vram_kv_cache_bytes: 3.1 * GIB,
  vram_overhead_bytes: 350 * MIB,
  vram_total_bytes: 12.65 * GIB,
  ram_weights_bytes: 8.4 * GIB,
  ram_total_bytes: 8.4 * GIB,
  vram_free_bytes: 11.2 * GIB,
  ram_free_bytes: 36 * GIB,
  effective_vram_reserve_bytes: 1.5 * GIB,
  vram_deficit_bytes: 2.95 * GIB,
  ram_deficit_bytes: 0,
  status: 'vram_low_warning',
  message: 'Pouca VRAM · faltam 3,0 GB além da reserva (aviso, não bloqueia).',
};

const ESTIMATE_CPU_EMBED: MemoryEstimate = {
  vram_layers_bytes: 0,
  vram_kv_cache_bytes: 0,
  vram_overhead_bytes: 0,
  vram_total_bytes: 0,
  ram_weights_bytes: 280 * MIB,
  ram_total_bytes: 420 * MIB,
  vram_free_bytes: 20.5 * GIB,
  ram_free_bytes: 42 * GIB,
  effective_vram_reserve_bytes: 1.5 * GIB,
  vram_deficit_bytes: 0,
  ram_deficit_bytes: 0,
  status: 'ok',
  message: null,
};

function buildPreview(profile: ProfileInput): CommandPreview {
  const exe = profile.executable_path || DEFAULT_SETTINGS.global_executable_path;
  const args = ['-m', profile.model_path || 'modelo.gguf', '-c', String(profile.context_size)];
  if (profile.processing_mode === 'cpu_only') {
    args.push('-ngl', '0');
  } else {
    args.push('-ngl', '999');
  }
  if (profile.processing_mode === 'hybrid') {
    args.push('-cmoe');
    if (profile.moe_cache_mib) {
      args.push('--moe-cache-mib', String(profile.moe_cache_mib));
    }
  }
  if (profile.role === 'embedding') {
    args.push('--embedding');
    if (profile.pooling) {
      args.push('--pooling', profile.pooling);
    }
  }
  args.push('--host', profile.host, '--port', String(profile.port), '--metrics');
  return {
    executable: exe,
    args,
    display_line: `"${exe}" ${args.join(' ')}`,
  };
}

function createMockProviders(args: ProfilesStoryArgs) {
  const profilesSignal = signal<Profile[]>(args.profiles);
  const selectedProfileIdSignal = signal<string>(args.selectedProfileId);
  const instancesSignal = signal<InstanceState[]>(args.instances);
  const settingsSignal = signal<AppSettings | null>(DEFAULT_SETTINGS);
  const memoryEstimateSignal = signal<MemoryEstimate | null>(args.memoryEstimate);
  const estimatingMemorySignal = signal<boolean>(false);
  const actionErrorSignal = signal<ApiError | null>(args.actionError);
  const activeTabSignal = signal<NavTab>('profiles');
  const toastMessageSignal = signal<string | null>(null);

  const mockStore: Partial<InstancesStore> = {
    profiles: profilesSignal,
    selectedProfileId: selectedProfileIdSignal,
    instances: instancesSignal,
    settings: settingsSignal,
    memoryEstimate: memoryEstimateSignal,
    estimatingMemory: estimatingMemorySignal,
    actionError: actionErrorSignal,
    activeTab: activeTabSignal,
    toastMessage: toastMessageSignal,
    showToast: (msg: string) => toastMessageSignal.set(msg),
    suggestNextPort: async (role: ProfileRole) => {
      const defaults: Record<ProfileRole, number> = {
        principal: 11435,
        auxiliary: 11436,
        embedding: 11437,
      };
      return defaults[role];
    },
    estimateProfileMemory: async () => args.memoryEstimate,
    saveProfile: async (id: string | null, input: ProfileInput) => {
      const saved: Profile = {
        ...PRINCIPAL_PROFILE,
        ...input,
        id: id ?? 'prof-new',
        slug: input.slug ?? 'novo-perfil',
        is_default: id === 'default',
        updated_at_utc: new Date().toISOString(),
      };
      return saved;
    },
    duplicateProfile: async () => null,
    deleteProfile: async () => undefined,
    restoreDefaultProfile: async () => undefined,
    startInstance: async () => undefined,
  };

  const mockApi: Partial<TauriClientService> = {
    previewProfileCommand: async (profile: ProfileInput) => buildPreview(profile),
    pickFile: async () => 'D:\\models\\selecionado.gguf',
  };

  return [
    { provide: InstancesStore, useValue: mockStore },
    { provide: TauriClientService, useValue: mockApi },
  ];
}

const meta: Meta<ProfilesStoryArgs> = {
  title: 'Screens/ProfilesView',
  component: ProfilesViewComponent,
  tags: ['autodocs'],
  parameters: {
    layout: 'fullscreen',
  },
  decorators: [
    (storyFn, context) => {
      const story = storyFn();
      const args = context.args as ProfilesStoryArgs;
      return {
        ...story,
        moduleMetadata: {
          ...story.moduleMetadata,
          providers: createMockProviders(args),
        },
        template: `
          <div class="min-h-screen bg-[var(--lsm-bg)] p-6">
            <app-profiles-view />
          </div>
        `,
      };
    },
    moduleMetadata({
      imports: [ProfilesViewComponent],
    }),
  ],
  args: {
    profiles: [PRINCIPAL_PROFILE, HYBRID_PROFILE, EMBEDDING_PROFILE],
    selectedProfileId: 'default',
    instances: [],
    memoryEstimate: ESTIMATE_OK,
    actionError: null,
  },
};

export default meta;
type Story = StoryObj<ProfilesStoryArgs>;

export const DefaultPrincipal: Story = {};

export const HybridMoeLowVramWarning: Story = {
  args: {
    selectedProfileId: 'prof-gemma-hybrid',
    memoryEstimate: ESTIMATE_LOW_VRAM,
  },
};

export const EmbeddingProfile: Story = {
  args: {
    selectedProfileId: 'prof-embed',
    memoryEstimate: ESTIMATE_CPU_EMBED,
  },
};

export const BusyInstanceReadonly: Story = {
  args: {
    selectedProfileId: 'prof-gemma-hybrid',
    memoryEstimate: ESTIMATE_LOW_VRAM,
    instances: [
      {
        profile_id: 'prof-gemma-hybrid',
        profile_name: 'Gemma 3 27B Híbrido',
        role: 'principal',
        slug: 'gemma-27b-hibrido',
        processing_mode: 'hybrid',
        port: 11435,
        context_size: 65536,
        status: 'active',
        activated_at_utc: '2026-12-01T10:05:00Z',
        activated_at_epoch_ms: 1796119500000,
        restart_attempt: 0,
        max_restart_attempts: 5,
        last_exit_code: null,
        last_error: null,
        pid: 14820,
        model_size_bytes: 16 * GIB,
        vram_snapshot: null,
        reattached: false,
        auto_restart_paused: false,
        telemetry: null,
        memory_warning: null,
        external_port_owner: null,
        ram_used_bytes: 8.4 * GIB,
        vram_used_bytes: 11.2 * GIB,
      },
    ],
  },
};
