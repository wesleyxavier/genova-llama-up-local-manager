import { TestBed } from '@angular/core/testing';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  DEFAULT_SHELL_BUFFER_LIMIT,
  InstancesStore,
  SHELL_FALLBACK_BATCH_MS,
} from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import {
  InstanceState,
  MemoryEstimate,
  Profile,
  ProfileInput,
  ProfileRole,
  ShellLine,
} from '../types/ipc';

function makeShellLine(profileId: string, seq: number): ShellLine {
  return {
    seq,
    profile_id: profileId,
    timestamp_utc: `2026-12-12T00:00:${String(seq % 60).padStart(2, '0')}Z`,
    stream: 'stdout',
    level: 'info',
    text: `line ${seq}`,
  };
}

function makeInstance(
  profileId: string,
  profileName: string,
  role: ProfileRole,
  port: number,
): InstanceState {
  return {
    profile_id: profileId,
    profile_name: profileName,
    role,
    slug: profileId,
    processing_mode: 'gpu',
    port,
    context_size: 8192,
    status: 'stopped',
    activated_at_utc: null,
    activated_at_epoch_ms: null,
    restart_attempt: 0,
    max_restart_attempts: 5,
    last_exit_code: null,
    last_error: null,
    pid: null,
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

function makeProfile(id: string, name: string, role: ProfileRole, port: number): Profile {
  return {
    id,
    slug: id,
    name,
    is_default: id === 'default',
    role,
    start_with_app: role === 'auxiliary',
    processing_mode: 'gpu',
    executable_path: null,
    model_path: `C:\\models\\${id}.gguf`,
    alias: null,
    moe_cache_mib: null,
    draft_model_path: null,
    draft_ngl: null,
    spec_type: null,
    spec_draft_n_max: null,
    mmproj_path: null,
    mmproj_cpu: false,
    context_size: 8192,
    parallel: 1,
    fit: 'on',
    flash_attention: true,
    warmup: true,
    batch_size: null,
    ubatch_size: null,
    cache_type_k: null,
    cache_type_v: null,
    reasoning_budget: null,
    reasoning_preserve: null,
    temp: null,
    top_p: null,
    top_k: null,
    threads: null,
    seed: null,
    jinja: false,
    load_mode: null,
    pooling: null,
    host: '127.0.0.1',
    allow_network_exposure: false,
    port,
    extra_args: [],
    created_at_utc: '2026-12-12T00:00:00Z',
    updated_at_utc: '2026-12-12T00:00:00Z',
  };
}

describe('InstancesStore batching, circular buffer, sorting and principal switch', () => {
  let listeners: Map<string, (payload: unknown) => void>;
  let apiMock: {
    listenEvent: ReturnType<typeof vi.fn>;
    listProfiles: ReturnType<typeof vi.fn>;
    listInstances: ReturnType<typeof vi.fn>;
    getVramStatus: ReturnType<typeof vi.fn>;
    listAlerts: ReturnType<typeof vi.fn>;
    getSettings: ReturnType<typeof vi.fn>;
    getOrphanInstances: ReturnType<typeof vi.fn>;
    getBuildInfo: ReturnType<typeof vi.fn>;
    getShellHistory: ReturnType<typeof vi.fn>;
    clearShellHistory: ReturnType<typeof vi.fn>;
    startInstance: ReturnType<typeof vi.fn>;
    estimateProfileMemory: ReturnType<typeof vi.fn>;
    suggestNextPort: ReturnType<typeof vi.fn>;
  };
  let store: InstancesStore;

  beforeEach(() => {
    listeners = new Map();
    apiMock = {
      listenEvent: vi.fn(async (event: string, handler: (payload: unknown) => void) => {
        listeners.set(event, handler);
        return () => {
          listeners.delete(event);
        };
      }),
      listProfiles: vi.fn(async () => []),
      listInstances: vi.fn(async () => []),
      getVramStatus: vi.fn(async () => ({
        vram: null,
        vram_error: null,
        host_stats: {
          sys_ram_used_bytes: 0,
          sys_ram_free_bytes: 16 * 1024 ** 3,
          sys_ram_total_bytes: 32 * 1024 ** 3,
          cpu_logical_cores: 8,
        },
        instance_memory: [],
      })),
      listAlerts: vi.fn(async () => []),
      getSettings: vi.fn(async () => null),
      getOrphanInstances: vi.fn(async () => []),
      getBuildInfo: vi.fn(async () => null),
      getShellHistory: vi.fn(async () => []),
      clearShellHistory: vi.fn(async () => undefined),
      startInstance: vi.fn(async () => makeInstance('default', 'Padrão', 'principal', 11435)),
      estimateProfileMemory: vi.fn(async (): Promise<MemoryEstimate> => ({
        vram_layers_bytes: 4 * 1024 ** 3,
        vram_kv_cache_bytes: 1024 ** 3,
        vram_overhead_bytes: 512 * 1024 ** 2,
        vram_total_bytes: 5.5 * 1024 ** 3,
        ram_weights_bytes: 0,
        ram_total_bytes: 256 * 1024 ** 2,
        vram_free_bytes: 10 * 1024 ** 3,
        ram_free_bytes: 20 * 1024 ** 3,
        effective_vram_reserve_bytes: 1.5 * 1024 ** 3,
        vram_deficit_bytes: 0,
        ram_deficit_bytes: 0,
        status: 'ok',
        message: null,
      })),
      suggestNextPort: vi.fn(async (role: ProfileRole) => {
        if (role === 'embedding') return 11437;
        if (role === 'auxiliary') return 11436;
        return 11435;
      }),
    };

    TestBed.configureTestingModule({
      providers: [InstancesStore, { provide: TauriClientService, useValue: apiMock }],
    });
    store = TestBed.inject(InstancesStore);
  });

  afterEach(() => {
    store.ngOnDestroy();
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it('batches shell lines in a single requestAnimationFrame flush', async () => {
    const rafQueue: FrameRequestCallback[] = [];
    const rafSpy = vi.fn((cb: FrameRequestCallback) => {
      rafQueue.push(cb);
      return rafQueue.length;
    });
    const cancelRafSpy = vi.fn();
    vi.stubGlobal('requestAnimationFrame', rafSpy);
    vi.stubGlobal('cancelAnimationFrame', cancelRafSpy);

    await store.init();
    const emitLine = listeners.get('instance:shell-line');
    expect(emitLine).toBeDefined();

    for (let i = 1; i <= 50; i++) {
      emitLine!(makeShellLine(i % 2 === 0 ? 'p1' : 'p2', i));
    }

    expect(rafSpy).toHaveBeenCalledTimes(1);
    expect(store.shellBuffers()['p1']).toBeUndefined();
    expect(store.shellBuffers()['p2']).toBeUndefined();

    rafQueue[0](16);

    expect(store.shellBuffers()['p1']).toHaveLength(25);
    expect(store.shellBuffers()['p2']).toHaveLength(25);
    expect(store.shellBuffers()['p1'][0].seq).toBe(2);
    expect(store.shellBuffers()['p1'][24].seq).toBe(50);
  });

  it('falls back to micro-window batching when requestAnimationFrame is unavailable', async () => {
    vi.useFakeTimers();
    vi.stubGlobal('requestAnimationFrame', undefined);

    await store.init();
    const emitLine = listeners.get('instance:shell-line')!;

    emitLine(makeShellLine('default', 1));
    emitLine(makeShellLine('default', 2));
    emitLine(makeShellLine('default', 3));

    expect(store.shellBuffers()['default']).toBeUndefined();

    vi.advanceTimersByTime(SHELL_FALLBACK_BATCH_MS);

    expect(store.shellBuffers()['default'].map((l) => l.seq)).toEqual([1, 2, 3]);
  });

  it('enforces default 5000-line circular buffer and configurable limit without touching disk', async () => {
    expect(store.shellBufferLimit()).toBe(DEFAULT_SHELL_BUFFER_LIMIT);

    for (let i = 1; i <= 5010; i++) {
      store.enqueueShellLine(makeShellLine('default', i));
    }
    store.flushShellQueue();

    const defaultBuf = store.shellBuffers()['default'];
    expect(defaultBuf).toHaveLength(5000);
    expect(defaultBuf[0].seq).toBe(11);
    expect(defaultBuf[4999].seq).toBe(5010);
    expect(apiMock.clearShellHistory).not.toHaveBeenCalled();

    store.setShellBufferLimit(5);
    expect(store.shellBuffers()['default'].map((l) => l.seq)).toEqual([
      5006, 5007, 5008, 5009, 5010,
    ]);

    store.enqueueShellLine(makeShellLine('default', 5011));
    store.enqueueShellLine(makeShellLine('default', 5012));
    store.flushShellQueue();

    expect(store.shellBuffers()['default'].map((l) => l.seq)).toEqual([
      5008, 5009, 5010, 5011, 5012,
    ]);
  });

  it('sorts instances by role priority principal -> embedding -> auxiliary', () => {
    store.instances.set([
      makeInstance('aux-z', 'Julia Z', 'auxiliary', 11438),
      makeInstance('emb-1', 'Embedding v5', 'embedding', 11437),
      makeInstance('aux-a', 'Julia A', 'auxiliary', 11436),
      makeInstance('pri-1', 'Qwen 3.6', 'principal', 11435),
    ]);

    expect(store.sortedInstances().map((i) => i.profile_id)).toEqual([
      'pri-1',
      'emb-1',
      'aux-a',
      'aux-z',
    ]);
  });

  it('opens switchPrincipalModal on PRINCIPAL_ALREADY_ACTIVE and confirms replacement', async () => {
    const p1 = makeProfile('p1', 'Gemma 4 12B', 'principal', 11435);
    const p2 = makeProfile('p2', 'Qwen 3.6 35B', 'principal', 11438);
    store.profiles.set([p1, p2]);

    apiMock.startInstance.mockRejectedValueOnce({
      code: 'PRINCIPAL_ALREADY_ACTIVE',
      message: 'O perfil Principal está ativo.',
      details: {
        active_profile_id: 'p1',
        active_profile_name: 'Gemma 4 12B',
        port: 11435,
      },
    });

    await store.startInstance('p2');

    expect(apiMock.startInstance).toHaveBeenCalledWith('p2', false);
    expect(store.actionError()).toBeNull();
    expect(store.switchPrincipalModal()).toEqual({
      targetProfileId: 'p2',
      targetProfileName: 'Qwen 3.6 35B',
      activeProfileId: 'p1',
      activeProfileName: 'Gemma 4 12B',
      port: 11435,
    });

    await store.confirmSwitchPrincipal();

    expect(apiMock.startInstance).toHaveBeenLastCalledWith('p2', true);
    expect(store.switchPrincipalModal()).toBeNull();
  });

  it('delegates estimateProfileMemory and suggestNextPort to TauriClientService', async () => {
    const input: ProfileInput = makeProfile('p2', 'Qwen 3.6 35B', 'principal', 11435);
    const estimate = await store.estimateProfileMemory(input);

    expect(apiMock.estimateProfileMemory).toHaveBeenCalledWith(input);
    expect(estimate?.status).toBe('ok');
    expect(store.memoryEstimate()?.status).toBe('ok');
    expect(store.estimatingMemory()).toBe(false);

    const suggestedPort = await store.suggestNextPort('embedding');
    expect(apiMock.suggestNextPort).toHaveBeenCalledWith('embedding');
    expect(suggestedPort).toBe(11437);
  });
});
