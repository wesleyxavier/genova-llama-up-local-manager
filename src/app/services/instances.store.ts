import { computed, inject, Injectable, OnDestroy, signal } from '@angular/core';
import { UnlistenFn } from '@tauri-apps/api/event';
import {
  ApiError,
  AppAlert,
  AppBuildInfo,
  AppSettings,
  InstanceState,
  InstanceTelemetry,
  OrphanInstanceInfo,
  Profile,
  ProfileInput,
  ShellLine,
  VramStatusResponse,
} from '../types/ipc';
import { TauriClientService } from './tauri-client.service';

export type NavTab = 'instances' | 'profiles' | 'shell' | 'settings';

@Injectable({ providedIn: 'root' })
export class InstancesStore implements OnDestroy {
  private readonly api = inject(TauriClientService);
  private readonly unlisteners: UnlistenFn[] = [];
  private vramTimer: ReturnType<typeof setInterval> | null = null;

  readonly activeTab = signal<NavTab>('instances');
  readonly selectedProfileId = signal<string>('default');
  readonly selectedShellProfileId = signal<string>('default');

  readonly profiles = signal<Profile[]>([]);
  readonly instances = signal<InstanceState[]>([]);
  readonly vramStatus = signal<VramStatusResponse | null>(null);
  readonly alerts = signal<AppAlert[]>([]);
  readonly shellBuffers = signal<Record<string, ShellLine[]>>({});
  readonly settings = signal<AppSettings | null>(null);
  readonly orphans = signal<OrphanInstanceInfo[]>([]);
  readonly buildInfo = signal<AppBuildInfo | null>(null);

  readonly closeConfirmOpen = signal<boolean>(false);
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
    }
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
        this.shellBuffers.update((map) => {
          const current = map[line.profile_id] ?? [];
          const next = current.length >= 2000 ? [...current.slice(1), line] : [...current, line];
          return { ...map, [line.profile_id]: next };
        });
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

  async loadShellHistory(profileId: string): Promise<void> {
    try {
      const history = await this.api.getShellHistory(profileId);
      this.shellBuffers.update((m) => ({ ...m, [profileId]: history }));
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

  async startInstance(profileId: string): Promise<void> {
    this.actionError.set(null);
    try {
      await this.api.startInstance(profileId);
      await this.refreshVram();
    } catch (err) {
      this.handleError(err);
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
    this.toastMessage.set(msg);
    setTimeout(() => {
      if (this.toastMessage() === msg) {
        this.toastMessage.set(null);
      }
    }, 4000);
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
