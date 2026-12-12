import { Injectable } from '@angular/core';
import { invoke } from '@tauri-apps/api/core';
import { listen, UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { disable as disableAutostart, enable as enableAutostart, isEnabled as isAutostartEnabled } from '@tauri-apps/plugin-autostart';
import { open, save } from '@tauri-apps/plugin-dialog';
import {
  AppAlert,
  AppBuildInfo,
  AppSettings,
  CleanLogsResult,
  CommandPreview,
  EraseSlotResult,
  HealthCheckResult,
  InstanceState,
  MemoryEstimate,
  OrphanInstanceInfo,
  PortOwnerInfo,
  Profile,
  ProfileInput,
  ProfileRole,
  ShellLine,
  VramStatusResponse,
} from '../types/ipc';

@Injectable({ providedIn: 'root' })
export class TauriClientService {
  private isTauriRuntime(): boolean {
    return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
  }

  async invokeCmd<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
    return invoke<T>(cmd, args);
  }

  async listenEvent<T>(event: string, handler: (payload: T) => void): Promise<UnlistenFn> {
    if (!this.isTauriRuntime()) {
      return () => undefined;
    }
    return listen<T>(event, (ev) => handler(ev.payload));
  }

  getBuildInfo(): Promise<AppBuildInfo> {
    return this.invokeCmd<AppBuildInfo>('get_build_info');
  }

  listProfiles(): Promise<Profile[]> {
    return this.invokeCmd<Profile[]>('list_profiles');
  }

  createProfile(input: ProfileInput): Promise<Profile> {
    return this.invokeCmd<Profile>('create_profile', { input });
  }

  duplicateProfile(sourceId: string, newName: string, newPort: number): Promise<Profile> {
    return this.invokeCmd<Profile>('duplicate_profile', {
      sourceId,
      newName,
      newPort,
    });
  }

  updateProfile(id: string, input: ProfileInput): Promise<Profile> {
    return this.invokeCmd<Profile>('update_profile', { id, input });
  }

  deleteProfile(id: string): Promise<void> {
    return this.invokeCmd<void>('delete_profile', { id });
  }

  restoreDefaultProfile(): Promise<Profile> {
    return this.invokeCmd<Profile>('restore_default_profile');
  }

  previewProfileCommand(profile: ProfileInput): Promise<CommandPreview> {
    return this.invokeCmd<CommandPreview>('preview_profile_command', { profile });
  }

  estimateProfileMemory(profile: ProfileInput): Promise<MemoryEstimate> {
    return this.invokeCmd<MemoryEstimate>('estimate_profile_memory', { profile });
  }

  inspectPortOwner(port: number): Promise<PortOwnerInfo | null> {
    return this.invokeCmd<PortOwnerInfo | null>('inspect_port_owner', { port });
  }

  suggestNextPort(role: ProfileRole): Promise<number> {
    return this.invokeCmd<number>('suggest_next_port', { role });
  }

  listInstances(): Promise<InstanceState[]> {
    return this.invokeCmd<InstanceState[]>('list_instances');
  }

  getVramStatus(): Promise<VramStatusResponse> {
    return this.invokeCmd<VramStatusResponse>('get_vram_status');
  }

  startInstance(profileId: string, forceReplacePrincipal?: boolean): Promise<InstanceState> {
    return this.invokeCmd<InstanceState>('start_instance', {
      profileId,
      forceReplacePrincipal,
    });
  }

  stopInstance(profileId: string): Promise<InstanceState> {
    return this.invokeCmd<InstanceState>('stop_instance', { profileId });
  }

  restartInstance(profileId: string): Promise<InstanceState> {
    return this.invokeCmd<InstanceState>('restart_instance', { profileId });
  }

  testInstanceHealth(profileId: string): Promise<HealthCheckResult> {
    return this.invokeCmd<HealthCheckResult>('test_instance_health', { profileId });
  }

  eraseSlotKvCache(profileId: string, slotId?: number): Promise<EraseSlotResult> {
    return this.invokeCmd<EraseSlotResult>('erase_slot_kv_cache', {
      profileId,
      slotId: slotId ?? 0,
    });
  }

  skipRestartBackoff(profileId: string): Promise<InstanceState> {
    return this.invokeCmd<InstanceState>('skip_restart_backoff', { profileId });
  }

  toggleAutoRestartPause(profileId: string, paused: boolean): Promise<InstanceState> {
    return this.invokeCmd<InstanceState>('toggle_auto_restart_pause', { profileId, paused });
  }

  clearInstanceError(profileId: string, retryNow = false): Promise<InstanceState> {
    return this.invokeCmd<InstanceState>('clear_instance_error', { profileId, retryNow });
  }

  increaseContextAndRestart(profileId: string, newContextSize: number): Promise<InstanceState> {
    return this.invokeCmd<InstanceState>('increase_context_and_restart', {
      profileId,
      newContextSize,
    });
  }

  getShellHistory(profileId: string, limit?: number): Promise<ShellLine[]> {
    return this.invokeCmd<ShellLine[]>('get_shell_history', { profileId, limit });
  }

  clearShellHistory(profileId: string): Promise<void> {
    return this.invokeCmd<void>('clear_shell_history', { profileId });
  }

  exportShellLogs(profileId: string, targetPath: string): Promise<void> {
    return this.invokeCmd<void>('export_shell_logs', { profileId, targetPath });
  }

  listAlerts(): Promise<AppAlert[]> {
    return this.invokeCmd<AppAlert[]>('list_alerts');
  }

  acknowledgeAlert(alertId: string): Promise<void> {
    return this.invokeCmd<void>('acknowledge_alert', { alertId });
  }

  getSettings(): Promise<AppSettings> {
    return this.invokeCmd<AppSettings>('get_settings');
  }

  updateSettings(settings: AppSettings): Promise<AppSettings> {
    return this.invokeCmd<AppSettings>('update_settings', { settings });
  }

  openDataFolder(): Promise<void> {
    return this.invokeCmd<void>('open_data_folder');
  }

  cleanOldLogs(): Promise<CleanLogsResult> {
    return this.invokeCmd<CleanLogsResult>('clean_old_logs');
  }

  exportBackupZip(targetPath: string): Promise<void> {
    return this.invokeCmd<void>('export_backup_zip', { targetPath });
  }

  importBackupZip(sourcePath: string): Promise<number> {
    return this.invokeCmd<number>('import_backup_zip', { sourcePath });
  }

  getOrphanInstances(): Promise<OrphanInstanceInfo[]> {
    return this.invokeCmd<OrphanInstanceInfo[]>('get_orphan_instances');
  }

  resolveOrphanInstance(profileId: string, action: 'terminate' | 'reattach'): Promise<InstanceState> {
    return this.invokeCmd<InstanceState>('resolve_orphan_instance', { profileId, action });
  }

  hideMainWindow(): Promise<void> {
    return this.invokeCmd<void>('hide_main_window');
  }

  shutdownAndQuit(): Promise<void> {
    return this.invokeCmd<void>('shutdown_and_quit');
  }

  async pickFile(title: string, extensions: string[], filterName: string): Promise<string | null> {
    const selected = await open({
      title,
      multiple: false,
      directory: false,
      filters: [{ name: filterName, extensions }],
    });
    return typeof selected === 'string' ? selected : null;
  }

  async pickSaveFile(title: string, defaultPath: string, extensions: string[], filterName: string): Promise<string | null> {
    return save({
      title,
      defaultPath,
      filters: [{ name: filterName, extensions }],
    });
  }

  async setAutostart(enabled: boolean): Promise<boolean> {
    if (!this.isTauriRuntime()) {
      return enabled;
    }
    if (enabled) {
      await enableAutostart();
    } else {
      await disableAutostart();
    }
    return isAutostartEnabled();
  }

  async getAutostartEnabled(): Promise<boolean> {
    if (!this.isTauriRuntime()) {
      return false;
    }
    return isAutostartEnabled();
  }

  minimizeWindow(): void {
    if (this.isTauriRuntime()) {
      void getCurrentWindow().minimize();
    }
  }

  toggleMaximizeWindow(): void {
    if (this.isTauriRuntime()) {
      void getCurrentWindow().toggleMaximize();
    }
  }

  closeWindow(): void {
    if (this.isTauriRuntime()) {
      void getCurrentWindow().close();
    }
  }
}
