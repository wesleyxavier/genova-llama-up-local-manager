import { computed, signal } from '@angular/core';
import type { Meta, StoryObj } from '@storybook/angular-vite';
import { moduleMetadata } from '@storybook/angular-vite';
import { InstancesStore, sortInstancesByRole } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import { AppAlert, InstanceState, Profile, ProfileRole, ShellLine } from '../types/ipc';
import { ShellViewComponent, ShellViewMode } from './shell-view.component';

interface ShellStoryArgs {
  initialViewMode: ShellViewMode;
  initialPaused: boolean;
  initialPausedNewLines: number;
  selectedProfileId: string;
  instances: InstanceState[];
  profiles: Profile[];
  buffers: Record<string, ShellLine[]>;
  alerts: AppAlert[];
}

function makeProfile(id: string, name: string, role: ProfileRole, port: number): Profile {
  return {
    id,
    slug: id,
    name,
    is_default: id === 'default',
    role,
    start_with_app: role === 'auxiliary',
    processing_mode: role === 'auxiliary' ? 'cpu_only' : 'gpu',
    executable_path: null,
    model_path: `C:\\models\\${id}.gguf`,
    alias: name,
    moe_cache_mib: null,
    draft_model_path: null,
    draft_ngl: null,
    spec_type: null,
    spec_draft_n_max: null,
    mmproj_path: null,
    mmproj_cpu: false,
    context_size: 32768,
    parallel: 1,
    fit: 'on',
    flash_attention: true,
    warmup: true,
    batch_size: 512,
    ubatch_size: 512,
    cache_type_k: 'q8_0',
    cache_type_v: 'q8_0',
    reasoning_budget: null,
    reasoning_preserve: null,
    temp: 0.2,
    top_p: null,
    top_k: null,
    threads: null,
    seed: null,
    jinja: true,
    load_mode: 'auto',
    pooling: role === 'embedding' ? 'mean' : null,
    host: '127.0.0.1',
    allow_network_exposure: false,
    port,
    extra_args: [],
    created_at_utc: '2026-12-12T00:00:00Z',
    updated_at_utc: '2026-12-12T00:00:00Z',
  };
}

function makeInstance(
  profileId: string,
  profileName: string,
  role: ProfileRole,
  port: number,
  status: InstanceState['status'],
): InstanceState {
  return {
    profile_id: profileId,
    profile_name: profileName,
    role,
    slug: profileId,
    processing_mode: role === 'auxiliary' ? 'cpu_only' : 'gpu',
    port,
    context_size: 32768,
    status,
    activated_at_utc: status === 'active' ? '2026-12-12T01:00:00Z' : null,
    activated_at_epoch_ms: status === 'active' ? 1797037200000 : null,
    restart_attempt: 0,
    max_restart_attempts: 5,
    last_exit_code: null,
    last_error: null,
    pid: status === 'active' ? 18420 + port : null,
    model_size_bytes: null,
    vram_snapshot: null,
    reattached: false,
    auto_restart_paused: false,
    telemetry: null,
    memory_warning: null,
    external_port_owner: null,
    ram_used_bytes: null,
    vram_used_bytes: null,
  };
}

const SAMPLE_PROFILES: Profile[] = [
  makeProfile('default', 'Gemma 4 Principal', 'principal', 11435),
  makeProfile('embed-v5', 'Embedding v5-nano', 'embedding', 11437),
  makeProfile('julia-1', 'Julia-1', 'auxiliary', 11436),
];

const SAMPLE_INSTANCES: InstanceState[] = [
  makeInstance('default', 'Gemma 4 Principal', 'principal', 11435, 'active'),
  makeInstance('embed-v5', 'Embedding v5-nano', 'embedding', 11437, 'stopped'),
  makeInstance('julia-1', 'Julia-1', 'auxiliary', 11436, 'active'),
];

const SAMPLE_BUFFERS: Record<string, ShellLine[]> = {
  default: [
    {
      seq: 1,
      profile_id: 'default',
      timestamp_utc: '2026-12-12T01:10:01Z',
      stream: 'stdout',
      level: 'info',
      text: 'build: 4921 (c81e9a2) with MSVC 19.42.34435.0 for x64',
    },
    {
      seq: 2,
      profile_id: 'default',
      timestamp_utc: '2026-12-12T01:10:02Z',
      stream: 'stderr',
      level: 'debug',
      text: 'llama_model_loader: loaded meta data with 34 key-value pairs and 412 tensors',
    },
    {
      seq: 3,
      profile_id: 'default',
      timestamp_utc: '2026-12-12T01:10:03Z',
      stream: 'stderr',
      level: 'warn',
      text: 'W llama_kv_cache_init: kv cache type q8_0 requested without flash attention fallback on slot 1',
    },
    {
      seq: 4,
      profile_id: 'default',
      timestamp_utc: '2026-12-12T01:10:04Z',
      stream: 'stdout',
      level: 'info',
      text: 'srv    listen: HTTP server listening on http://127.0.0.1:11435',
    },
    {
      seq: 5,
      profile_id: 'default',
      timestamp_utc: '2026-12-12T01:10:09Z',
      stream: 'stderr',
      level: 'error',
      text: 'E slot 0: prompt length 36400 exceeds configured n_ctx (32768)',
      error_category: 'context_limit_exceeded',
    },
  ],
  'julia-1': [
    {
      seq: 1,
      profile_id: 'julia-1',
      timestamp_utc: '2026-12-12T01:10:02Z',
      stream: 'stdout',
      level: 'info',
      text: 'Julia-1 iniciada em modo Somente CPU (-ngl 0) na porta 11436',
    },
    {
      seq: 2,
      profile_id: 'julia-1',
      timestamp_utc: '2026-12-12T01:10:05Z',
      stream: 'stderr',
      level: 'warn',
      text: 'W threadpool: usando 8 de 16 threads lógicas disponíveis',
    },
    {
      seq: 3,
      profile_id: 'julia-1',
      timestamp_utc: '2026-12-12T01:10:08Z',
      stream: 'stdout',
      level: 'info',
      text: 'GET /health 200 OK (2 ms)',
    },
  ],
  'embed-v5': [],
};

function createMockProviders(args: ShellStoryArgs) {
  const selectedShellProfileId = signal<string>(args.selectedProfileId);
  const instances = signal<InstanceState[]>(args.instances);
  const profiles = signal<Profile[]>(args.profiles);
  const shellBuffers = signal<Record<string, ShellLine[]>>(args.buffers);
  const alerts = signal<AppAlert[]>(args.alerts);
  const toastMessage = signal<string | null>(null);

  const mockStore: Partial<InstancesStore> = {
    selectedShellProfileId,
    instances,
    sortedInstances: computed(() => sortInstancesByRole(instances())),
    profiles,
    shellBuffers,
    alerts,
    unacknowledgedAlerts: computed(() => alerts().filter((a) => !a.acknowledged)),
    toastMessage,
    loadShellHistory: async () => undefined,
    clearShellBuffer: (profileId: string) => {
      shellBuffers.update((m) => ({ ...m, [profileId]: [] }));
    },
    showToast: (msg: string) => toastMessage.set(msg),
    handleError: () => undefined,
    acknowledgeAlert: async () => undefined,
    openShellFor: () => undefined,
    openProfileEditor: () => undefined,
    increaseContextAndRestart: async () => undefined,
    eraseKvCache: async () => undefined,
  };

  const mockApi: Partial<TauriClientService> = {
    pickSaveFile: async () => 'C:\\Logs\\default.log',
    exportShellLogs: async () => undefined,
    clearShellHistory: async () => undefined,
  };

  return [
    { provide: InstancesStore, useValue: mockStore },
    { provide: TauriClientService, useValue: mockApi },
  ];
}

const meta: Meta<ShellStoryArgs> = {
  title: 'Screens/ShellView',
  component: ShellViewComponent,
  tags: ['autodocs'],
  parameters: {
    layout: 'fullscreen',
  },
  decorators: [
    (storyFn, context) => {
      const story = storyFn();
      const args = context.args as ShellStoryArgs;
      return {
        ...story,
        moduleMetadata: {
          ...story.moduleMetadata,
          providers: createMockProviders(args),
        },
        template: `
          <div class="h-[680px] bg-[var(--lsm-bg)] p-5">
            <app-shell-view
              [initialViewMode]="initialViewMode"
              [initialPaused]="initialPaused"
              [initialPausedNewLines]="initialPausedNewLines"
            />
          </div>
        `,
      };
    },
    moduleMetadata({
      imports: [ShellViewComponent],
    }),
  ],
  args: {
    initialViewMode: 'single',
    initialPaused: false,
    initialPausedNewLines: 0,
    selectedProfileId: 'default',
    instances: SAMPLE_INSTANCES,
    profiles: SAMPLE_PROFILES,
    buffers: SAMPLE_BUFFERS,
    alerts: [],
  },
};

export default meta;
type Story = StoryObj<ShellStoryArgs>;

export const Individual: Story = {};

export const SplitMode: Story = {
  args: {
    initialViewMode: 'split',
  },
};

export const UnifiedMode: Story = {
  args: {
    initialViewMode: 'unified',
  },
};

export const PausedOnScroll: Story = {
  args: {
    initialViewMode: 'single',
    initialPaused: true,
    initialPausedNewLines: 14,
  },
};

export const EmptyBuffer: Story = {
  args: {
    initialViewMode: 'single',
    selectedProfileId: 'embed-v5',
    buffers: {
      default: [],
      'julia-1': [],
      'embed-v5': [],
    },
  },
};
