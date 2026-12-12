import { signal } from '@angular/core';
import type { Meta, StoryObj } from '@storybook/angular-vite';
import { moduleMetadata } from '@storybook/angular-vite';
import { InstancesStore } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import { ApiError, AppBuildInfo, AppSettings } from '../types/ipc';
import { SettingsViewComponent } from './settings-view.component';

interface SettingsStoryArgs {
  settings: AppSettings;
  buildInfo: AppBuildInfo;
  actionError: ApiError | null;
}

const DEFAULT_SETTINGS: AppSettings = {
  schema_version: 2,
  global_executable_path: 'C:\\llama.cpp\\build\\bin\\Release\\llama-server.exe',
  autostart_enabled: false,
  minimize_to_tray_on_close: true,
  vram_context_reserve_bytes: 2 * 1024 ** 3,
  vram_tolerance_bytes: 500 * 1024 * 1024,
  startup_timeout_secs: 120,
  max_shell_log_bytes: 10 * 1024 * 1024,
  max_rotated_files: 5,
  local_api_enabled: false,
  local_api_port: 11440,
};

const DEFAULT_BUILD_INFO: AppBuildInfo = {
  app_version: '2.0.0',
  tauri_version: '2.12.7',
  data_dir: 'C:\\Users\\User\\AppData\\Roaming\\LlamaServerManager',
  config_warning: null,
};

function createMockProviders(args: SettingsStoryArgs) {
  const settingsSignal = signal<AppSettings | null>(args.settings);
  const buildInfoSignal = signal<AppBuildInfo | null>(args.buildInfo);
  const actionErrorSignal = signal<ApiError | null>(args.actionError);
  const toastMessageSignal = signal<string | null>(null);

  const mockStore: Partial<InstancesStore> = {
    settings: settingsSignal,
    buildInfo: buildInfoSignal,
    actionError: actionErrorSignal,
    toastMessage: toastMessageSignal,
    showToast: (msg: string) => toastMessageSignal.set(msg),
    handleError: (err: unknown) => {
      if (err && typeof err === 'object' && 'code' in err && 'message' in err) {
        actionErrorSignal.set(err as ApiError);
      } else {
        actionErrorSignal.set({ code: 'STORAGE_ERROR', message: String(err) });
      }
    },
    reloadAll: async () => undefined,
  };

  const mockApi: Partial<TauriClientService> = {
    getAutostartEnabled: async () => args.settings.autostart_enabled,
    setAutostart: async (enabled: boolean) => enabled,
    updateSettings: async (next: AppSettings) => next,
    openDataFolder: async () => undefined,
    cleanOldLogs: async () => ({ deleted_files: 3, freed_bytes: 14.5 * 1024 * 1024 }),
    pickFile: async () => 'C:\\llama.cpp\\build\\bin\\Release\\llama-server.exe',
    pickSaveFile: async () => 'C:\\Backups\\llama-server-manager-backup.zip',
    exportBackupZip: async () => undefined,
    importBackupZip: async () => 3,
  };

  return [
    { provide: InstancesStore, useValue: mockStore },
    { provide: TauriClientService, useValue: mockApi },
  ];
}

const meta: Meta<SettingsStoryArgs> = {
  title: 'Screens/SettingsView',
  component: SettingsViewComponent,
  tags: ['autodocs'],
  parameters: {
    layout: 'fullscreen',
  },
  decorators: [
    (storyFn, context) => {
      const story = storyFn();
      const args = context.args as SettingsStoryArgs;
      return {
        ...story,
        moduleMetadata: {
          ...story.moduleMetadata,
          providers: createMockProviders(args),
        },
        template: `
          <div class="min-h-screen bg-[var(--lsm-bg)] p-6">
            <app-settings-view />
          </div>
        `,
      };
    },
    moduleMetadata({
      imports: [SettingsViewComponent],
    }),
  ],
  args: {
    settings: DEFAULT_SETTINGS,
    buildInfo: DEFAULT_BUILD_INFO,
    actionError: null,
  },
};

export default meta;
type Story = StoryObj<SettingsStoryArgs>;

export const Default: Story = {};

export const LocalApiEnabled: Story = {
  args: {
    settings: {
      ...DEFAULT_SETTINGS,
      autostart_enabled: true,
      local_api_enabled: true,
      local_api_port: 11445,
      vram_context_reserve_bytes: 3 * 1024 ** 3,
      vram_tolerance_bytes: 256 * 1024 * 1024,
    },
  },
};

export const WithValidationError: Story = {
  args: {
    actionError: {
      code: 'VALIDATION_ERROR',
      field: 'vram_tolerance_bytes',
      message: 'A tolerância de VRAM não pode exceder a reserva configurada.',
    },
  },
};

export const EmptyExecutable: Story = {
  args: {
    settings: {
      ...DEFAULT_SETTINGS,
      global_executable_path: '',
    },
  },
};
