import { computed, inject, Injectable, OnDestroy, signal } from '@angular/core';
import { UnlistenFn } from '@tauri-apps/api/event';
import {
  ApiError,
  AppAlert,
  AppBuildInfo,
  AppSettings,
  InstanceState,
  InstanceTelemetry,
  MemoryEstimate,
  OrphanInstanceInfo,
  Profile,
  ProfileInput,
  ProfileRole,
  ShellLine,
  VramStatusResponse,
} from '../types/ipc';
import { TauriClientService } from './tauri-client.service';

export type NavTab = 'instances' | 'profiles' | 'shell' | 'settings';

export const DEFAULT_SHELL_BUFFER_LIMIT = 5000;
export const SHELL_FALLBACK_BATCH_MS = 16;

export interface SwitchPrincipalModalState {
  targetProfileId: string;
  targetProfileName: string;
  activeProfileId?: string;
  activeProfileName: string;
  port: number;
}

const ROLE_SORT_ORDER: Record<ProfileRole, number> = {
  principal: 0,
  embedding: 1,
  auxiliary: 2,
};

const DEFAULT_ROLE_PORT: Record<ProfileRole, number> = {
  principal: 11435,
  auxiliary: 11436,
  embedding: 11437,
};

export function sortInstancesByRole(instances: readonly InstanceState[]): InstanceState[] {
  return [...instances].sort((a, b) => {
    const roleDiff = (ROLE_SORT_ORDER[a.role] ?? 99) - (ROLE_SORT_ORDER[b.role] ?? 99);
    if (roleDiff !== 0) return roleDiff;
    const nameDiff = a.profile_name.localeCompare(b.profile_name, 'pt-BR', { sensitivity: 'base' });
    if (nameDiff !== 0) return nameDiff;
    return a.port - b.port;
  });
}

@Injectable({ providedIn: 'root' })
export class InstancesStore implements OnDestroy {
  private readonly api = inject(TauriClientService);
  private readonly unlisteners: UnlistenFn[] = [];
  private readonly pendingShellQueue: ShellLine[] = [];
  private vramTimer: ReturnType<typeof setInterval> | null = null;
  private toastTimer: ReturnType<typeof setTimeout> | null = null;
  private shellFlushRafId: number | null = null;
  private shellFlushTimeoutId: ReturnType<typeof setTimeout> | null = null;
  private memoryEstimateSeq = 0;

  readonly activeTab = signal<NavTab>('instances');
  readonly selectedProfileId = signal<string>('default');
  readonly selectedShellProfileId = signal<string>('default');

  readonly profiles = signal<Profile[]>([]);
  readonly instances = signal<InstanceState[]>([]);
  readonly sortedInstances = computed(() => sortInstancesByRole(this.instances()));
  readonly vramStatus = signal<VramStatusResponse | null>(null);
  readonly alerts = signal<AppAlert[]>([]);
  readonly shellBuffers = signal<Record<string, ShellLine[]>>({});
  readonly shellBufferLimit = signal<number>(DEFAULT_SHELL_BUFFER_LIMIT);
  readonly settings = signal<AppSettings | null>(null);
  readonly orphans = signal<OrphanInstanceInfo[]>([]);
  readonly buildInfo = signal<AppBuildInfo | null>(null);

  readonly closeConfirmOpen = signal<boolean>(false);
  readonly switchPrincipalModal = signal<SwitchPrincipalModalState | null>(null);
  readonly memoryEstimate = signal<MemoryEstimate | null>(null);
  readonly estimatingMemory = signal<boolean>(false);
  readonly actionError = signal<ApiError | null>(null);
  readonly toastMessage = signal<string | null>(null);

  readonly activeInstancesCount = computed(
    () => this.instances().filter((i) => i.status === 'active').length,
  );

  readonly busyInstancesCount = computed(
    () =>
      this.instances().filter((i) =>
        ['active', 'starting', 'restarting'].includes(i.status),
      ).length,
  );

  readonly unacknowledgedAlerts = computed(
    () => this.alerts().filter((a) => !a.acknowledged),
  );

  readonly latestContextAlert = computed(
    () => this.unacknowledgedAlerts().find((a) => a.kind === 'context_limit_exceeded') ?? null,
  );

  async init(): Promise<void> {
    await this.attachListeners();
    await this.reloadAll();
    this.vramTimer = setInterval(() => {
      void this.refreshVram();
    }, 5000);
  }

  ngOnDestroy(): void {
    for (const u of this.unlisteners) {
      u();
    }
    if (this.vramTimer) {
      clearInterval(this.vramTimer);
      this.vramTimer = null;
    }
    if (this.toastTimer) {
      clearTimeout(this.toastTimer);
      this.toastTimer = null;
    }
    if (this.shellFlushRafId !== null && typeof globalThis.cancelAnimationFrame === 'function') {
      globalThis.cancelAnimationFrame(this.shellFlushRafId);
      this.shellFlushRafId = null;
    }
    if (this.shellFlushTimeoutId !== null) {
      clearTimeout(this.shellFlushTimeoutId);
      this.shellFlushTimeoutId = null;
    }
    this.pendingShellQueue.length = 0;
  }

  private async attachListeners(): Promise<void> {
    this.unlisteners.push(
      await this.api.listenEvent<InstanceState>('instance:state-changed', (updated) => {
        this.instances.update((list) => {
          const exists = list.some((i) => i.profile_id === updated.profile_id);
          if (!exists) return [...list, updated];
          return list.map((i) => (i.profile_id === updated.profile_id ? updated : i));
        });
      }),
      await this.api.listenEvent<ShellLine>('instance:shell-line', (line) => {
        this.enqueueShellLine(line);
      }),
      await this.api.listenEvent<AppAlert>('alert:triggered', (alert) => {
        this.alerts.update((list) => [alert, ...list.slice(0, 99)]);
      }),
      await this.api.listenEvent<VramStatusResponse>('vram:updated', (vram) => {
        this.vramStatus.set(vram);
      }),
      await this.api.listenEvent<{ profile_id: string; telemetry: InstanceTelemetry }>(
        'telemetry:updated',
        ({ profile_id, telemetry }) => {
          this.instances.update((list) =>
            list.map((i) => (i.profile_id === profile_id ? { ...i, telemetry } : i)),
          );
        },
      ),
      await this.api.listenEvent<OrphanInstanceInfo[]>('recovery:orphans-found', (list) => {
        this.orphans.set(list);
      }),
      await this.api.listenEvent<void>('app:confirm-close-requested', () => {
        this.closeConfirmOpen.set(true);
      }),
    );
  }

  async reloadAll(): Promise<void> {
    try {
      const [profiles, instances, vram, alerts, settings, orphans, buildInfo] = await Promise.all([
        this.api.listProfiles(),
        this.api.listInstances(),
        this.api.getVramStatus(),
        this.api.listAlerts(),
        this.api.getSettings(),
        this.api.getOrphanInstances(),
        this.api.getBuildInfo(),
      ]);
      this.profiles.set(profiles);
      this.instances.set(instances);
      this.vramStatus.set(vram);
      this.alerts.set(alerts);
      this.settings.set(settings);
      this.orphans.set(orphans);
      this.buildInfo.set(buildInfo);

      if (profiles.length > 0 && !profiles.some((p) => p.id === this.selectedProfileId())) {
        this.selectedProfileId.set(profiles[0].id);
      }
      if (profiles.length > 0 && !profiles.some((p) => p.id === this.selectedShellProfileId())) {
        this.selectedShellProfileId.set(profiles[0].id);
      }
    } catch (err) {
      this.handleError(err);
    }
  }

  async refreshVram(): Promise<void> {
    try {
      this.vramStatus.set(await this.api.getVramStatus());
    } catch {
      // Ignore background refresh error
    }
  }

  setShellBufferLimit(limit: number): void {
    const normalized = Number.isFinite(limit)
      ? Math.max(1, Math.floor(limit))
      : DEFAULT_SHELL_BUFFER_LIMIT;
    this.shellBufferLimit.set(normalized);
    this.shellBuffers.update((map) => {
      let changed = false;
      const next: Record<string, ShellLine[]> = {};
      for (const [profileId, lines] of Object.entries(map)) {
        if (lines.length > normalized) {
          next[profileId] = lines.slice(-normalized);
          changed = true;
        } else {
          next[profileId] = lines;
        }
      }
      return changed ? next : map;
    });
  }

  enqueueShellLine(line: ShellLine): void {
    this.pendingShellQueue.push(line);
    this.scheduleShellFlush();
  }

  private scheduleShellFlush(): void {
    if (this.shellFlushRafId !== null || this.shellFlushTimeoutId !== null) {
      return;
    }
    if (typeof globalThis.requestAnimationFrame === 'function') {
      this.shellFlushRafId = globalThis.requestAnimationFrame(() => {
        this.shellFlushRafId = null;
        this.flushShellQueue();
      });
    } else {
      this.shellFlushTimeoutId = setTimeout(() => {
        this.shellFlushTimeoutId = null;
        this.flushShellQueue();
      }, SHELL_FALLBACK_BATCH_MS);
    }
  }

  flushShellQueue(): void {
    if (this.pendingShellQueue.length === 0) {
      return;
    }
    const batch = this.pendingShellQueue.splice(0, this.pendingShellQueue.length);
    const grouped = new Map<string, ShellLine[]>();
    for (const line of batch) {
      const bucket = grouped.get(line.profile_id);
      if (bucket) {
        bucket.push(line);
      } else {
        grouped.set(line.profile_id, [line]);
      }
    }

    const limit = this.shellBufferLimit();
    this.shellBuffers.update((map) => {
      const nextMap: Record<string, ShellLine[]> = { ...map };
      for (const [profileId, incoming] of grouped) {
        const current = nextMap[profileId] ?? [];
        if (incoming.length >= limit) {
          nextMap[profileId] = incoming.slice(-limit);
        } else if (current.length + incoming.length <= limit) {
          nextMap[profileId] = [...current, ...incoming];
        } else {
          const keepCount = limit - incoming.length;
          nextMap[profileId] = [...current.slice(current.length - keepCount), ...incoming];
        }
      }
      return nextMap;
    });
  }

  clearShellBuffer(profileId: string): void {
    for (let i = this.pendingShellQueue.length - 1; i >= 0; i--) {
      if (this.pendingShellQueue[i].profile_id === profileId) {
        this.pendingShellQueue.splice(i, 1);
      }
    }
    this.shellBuffers.update((m) => ({ ...m, [profileId]: [] }));
  }

  async loadShellHistory(profileId: string): Promise<void> {
    try {
      const history = await this.api.getShellHistory(profileId);
      const limit = this.shellBufferLimit();
      const trimmed = history.length > limit ? history.slice(-limit) : history;
      this.shellBuffers.update((m) => ({ ...m, [profileId]: trimmed }));
    } catch (err) {
      this.handleError(err);
    }
  }

  openShellFor(profileId: string): void {
    this.selectedShellProfileId.set(profileId);
    this.activeTab.set('shell');
    void this.loadShellHistory(profileId);
  }

  openProfileEditor(profileId: string): void {
    this.selectedProfileId.set(profileId);
    this.activeTab.set('profiles');
  }

  async startInstance(profileId: string, forceReplacePrincipal = false): Promise<void> {
    this.actionError.set(null);
    try {
      await this.api.startInstance(profileId, forceReplacePrincipal);
      if (forceReplacePrincipal) {
        this.switchPrincipalModal.set(null);
      }
      await this.refreshVram();
    } catch (err) {
      if (!forceReplacePrincipal && this.isPrincipalAlreadyActiveError(err)) {
        const details = err.details ?? {};
        const targetProfile =
          this.profiles().find((p) => p.id === profileId) ??
          this.instances().find((i) => i.profile_id === profileId);
        const targetProfileName =
          targetProfile && 'name' in targetProfile
            ? targetProfile.name
            : (targetProfile?.profile_name ?? profileId);
        this.switchPrincipalModal.set({
          targetProfileId: profileId,
          targetProfileName,
          activeProfileId:
            typeof details['active_profile_id'] === 'string'
              ? details['active_profile_id']
              : undefined,
          activeProfileName:
            typeof details['active_profile_name'] === 'string'
              ? details['active_profile_name']
              : 'Principal ativo',
          port: typeof details['port'] === 'number' ? details['port'] : DEFAULT_ROLE_PORT.principal,
        });
        return;
      }
      this.handleError(err);
    }
  }

  async confirmSwitchPrincipal(): Promise<void> {
    const modal = this.switchPrincipalModal();
    if (!modal) {
      return;
    }
    this.switchPrincipalModal.set(null);
    await this.startInstance(modal.targetProfileId, true);
  }

  cancelSwitchPrincipal(): void {
    this.switchPrincipalModal.set(null);
  }

  async estimateProfileMemory(profile: ProfileInput): Promise<MemoryEstimate | null> {
    const seq = ++this.memoryEstimateSeq;
    this.estimatingMemory.set(true);
    try {
      const estimate = await this.api.estimateProfileMemory(profile);
      if (seq === this.memoryEstimateSeq) {
        this.memoryEstimate.set(estimate);
      }
      return estimate;
    } catch {
      return null;
    } finally {
      if (seq === this.memoryEstimateSeq) {
        this.estimatingMemory.set(false);
      }
    }
  }

  async suggestNextPort(role: ProfileRole): Promise<number> {
    try {
      return await this.api.suggestNextPort(role);
    } catch {
      const usedPorts = new Set(this.profiles().map((p) => p.port));
      let candidate = DEFAULT_ROLE_PORT[role] ?? 11435;
      while (usedPorts.has(candidate) && candidate < 65535) {
        candidate += 1;
      }
      return candidate;
    }
  }

  async stopInstance(profileId: string): Promise<void> {
    this.actionError.set(null);
    try {
      await this.api.stopInstance(profileId);
      await this.refreshVram();
    } catch (err) {
      this.handleError(err);
    }
  }

  async restartInstance(profileId: string): Promise<void> {
    this.actionError.set(null);
    try {
      await this.api.restartInstance(profileId);
      await this.refreshVram();
    } catch (err) {
      this.handleError(err);
    }
  }

  async increaseContextAndRestart(profileId: string, newContextSize: number): Promise<void> {
    this.actionError.set(null);
    try {
      await this.api.increaseContextAndRestart(profileId, newContextSize);
      this.profiles.set(await this.api.listProfiles());
      this.showToast(`Contexto ajustado para -c ${newContextSize} e instância reiniciada.`);
    } catch (err) {
      this.handleError(err);
    }
  }

  async eraseKvCache(profileId: string): Promise<void> {
    try {
      const res = await this.api.eraseSlotKvCache(profileId, 0);
      this.showToast(`KV Cache do slot ${res.id_slot} limpo (${res.n_erased} tokens).`);
    } catch (err) {
      this.handleError(err);
    }
  }

  async acknowledgeAlert(alertId: string): Promise<void> {
    await this.api.acknowledgeAlert(alertId);
    this.alerts.update((list) =>
      list.map((a) => (a.id === alertId ? { ...a, acknowledged: true } : a)),
    );
  }

  /** Dispensa todas as notificações pendentes de uma vez. */
  async acknowledgeAllAlerts(): Promise<void> {
    const pending = this.unacknowledgedAlerts().map((a) => a.id);
    if (pending.length === 0) return;
    try {
      await Promise.all(pending.map((id) => this.api.acknowledgeAlert(id)));
      const done = new Set(pending);
      this.alerts.update((list) =>
        list.map((a) => (done.has(a.id) ? { ...a, acknowledged: true } : a)),
      );
    } catch (err) {
      this.handleError(err);
    }
  }

  async saveProfile(id: string | null, input: ProfileInput): Promise<Profile | null> {
    this.actionError.set(null);
    try {
      const saved = id
        ? await this.api.updateProfile(id, input)
        : await this.api.createProfile(input);
      this.profiles.set(await this.api.listProfiles());
      this.instances.set(await this.api.listInstances());
      this.selectedProfileId.set(saved.id);
      this.showToast(`Perfil "${saved.name}" salvo.`);
      return saved;
    } catch (err) {
      this.handleError(err);
      return null;
    }
  }

  async duplicateProfile(sourceId: string, newName: string, newPort: number): Promise<Profile | null> {
    this.actionError.set(null);
    try {
      const copy = await this.api.duplicateProfile(sourceId, newName, newPort);
      this.profiles.set(await this.api.listProfiles());
      this.instances.set(await this.api.listInstances());
      this.selectedProfileId.set(copy.id);
      this.showToast(`Perfil "${copy.name}" duplicado.`);
      return copy;
    } catch (err) {
      this.handleError(err);
      return null;
    }
  }

  async deleteProfile(id: string): Promise<void> {
    this.actionError.set(null);
    try {
      await this.api.deleteProfile(id);
      const list = await this.api.listProfiles();
      this.profiles.set(list);
      this.instances.set(await this.api.listInstances());
      if (list.length > 0) {
        this.selectedProfileId.set(list[0].id);
      }
      this.showToast('Perfil excluído.');
    } catch (err) {
      this.handleError(err);
    }
  }

  async restoreDefaultProfile(): Promise<void> {
    this.actionError.set(null);
    try {
      await this.api.restoreDefaultProfile();
      this.profiles.set(await this.api.listProfiles());
      this.instances.set(await this.api.listInstances());
      this.showToast('Perfil padrão restaurado aos valores de fábrica.');
    } catch (err) {
      this.handleError(err);
    }
  }

  async resolveOrphan(profileId: string, action: 'terminate' | 'reattach'): Promise<void> {
    try {
      await this.api.resolveOrphanInstance(profileId, action);
      this.orphans.update((list) => list.filter((o) => o.profile_id !== profileId));
      this.instances.set(await this.api.listInstances());
    } catch (err) {
      this.handleError(err);
    }
  }

  showToast(msg: string): void {
    if (this.toastTimer) {
      clearTimeout(this.toastTimer);
    }
    this.toastMessage.set(msg);
    this.toastTimer = setTimeout(() => {
      this.toastTimer = null;
      if (this.toastMessage() === msg) {
        this.toastMessage.set(null);
      }
    }, 4000);
  }

  private isPrincipalAlreadyActiveError(err: unknown): err is ApiError {
    return (
      err !== null &&
      typeof err === 'object' &&
      'code' in err &&
      (err as ApiError).code === 'PRINCIPAL_ALREADY_ACTIVE'
    );
  }

  handleError(err: unknown): void {
    if (err && typeof err === 'object' && 'code' in err && 'message' in err) {
      this.actionError.set(err as ApiError);
    } else {
      this.actionError.set({
        code: 'STORAGE_ERROR',
        message: String(err),
      });
    }
  }
}
