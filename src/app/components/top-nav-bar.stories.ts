import { computed, signal } from '@angular/core';
import { moduleMetadata, type Meta, type StoryObj } from '@storybook/angular-vite';
import { InstancesStore, NavTab } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import { VramStatusResponse } from '../types/ipc';
import { TopNavBarComponent } from './top-nav-bar.component';

const GIB = 1024 ** 3;

function createVramStatus(usedGb: number, totalGb: number): VramStatusResponse {
  const totalBytes = Math.round(totalGb * GIB);
  const usedBytes = Math.round(usedGb * GIB);
  return {
    vram: {
      gpu_name: 'NVIDIA GeForce RTX 4090',
      total_bytes: totalBytes,
      used_bytes: usedBytes,
      free_bytes: Math.max(0, totalBytes - usedBytes),
      gpu_temperature_c: 54,
      driver_version: '566.14',
    },
    vram_error: null,
    host_stats: {
      sys_ram_used_bytes: 18 * GIB,
      sys_ram_free_bytes: 46 * GIB,
      sys_ram_total_bytes: 64 * GIB,
      cpu_logical_cores: 24,
    },
    instance_memory: [],
  };
}

function createMockProviders(opts: {
  activeTab?: NavTab;
  activeCount?: number;
  vramStatus?: VramStatusResponse | null;
}) {
  const activeTab = signal<NavTab>(opts.activeTab ?? 'instances');
  const activeCount = signal<number>(opts.activeCount ?? 0);
  const vramStatus = signal<VramStatusResponse | null>(
    opts.vramStatus !== undefined ? opts.vramStatus : createVramStatus(2.4, 24.0),
  );

  const storeMock = {
    activeTab,
    activeInstancesCount: computed(() => activeCount()),
    vramStatus,
  };

  const tauriMock: Partial<TauriClientService> = {
    minimizeWindow: () => undefined,
    toggleMaximizeWindow: () => undefined,
    closeWindow: () => undefined,
  };

  return [
    { provide: InstancesStore, useValue: storeMock },
    { provide: TauriClientService, useValue: tauriMock },
  ];
}

const meta: Meta<TopNavBarComponent> = {
  title: 'Layout/TopNavBar',
  component: TopNavBarComponent,
  tags: ['autodocs'],
  parameters: {
    layout: 'fullscreen',
  },
};

export default meta;
type Story = StoryObj<TopNavBarComponent>;

export const ReadyState: Story = {
  decorators: [
    moduleMetadata({
      providers: createMockProviders({
        activeTab: 'instances',
        activeCount: 0,
        vramStatus: createVramStatus(2.4, 24.0),
      }),
    }),
  ],
};

export const DaemonActive: Story = {
  decorators: [
    moduleMetadata({
      providers: createMockProviders({
        activeTab: 'instances',
        activeCount: 2,
        vramStatus: createVramStatus(14.2, 24.0),
      }),
    }),
  ],
};

export const LogsTabActive: Story = {
  decorators: [
    moduleMetadata({
      providers: createMockProviders({
        activeTab: 'shell',
        activeCount: 1,
        vramStatus: createVramStatus(9.8, 24.0),
      }),
    }),
  ],
};

export const VramUnavailable: Story = {
  decorators: [
    moduleMetadata({
      providers: createMockProviders({
        activeTab: 'profiles',
        activeCount: 0,
        vramStatus: null,
      }),
    }),
  ],
};

export const CompactViewport: Story = {
  decorators: [
    moduleMetadata({
      providers: createMockProviders({
        activeTab: 'instances',
        activeCount: 1,
        vramStatus: createVramStatus(11.6, 24.0),
      }),
    }),
  ],
  render: () => ({
    template: `
      <div class="w-[620px] max-w-full border border-[var(--lsm-border-subtle)] bg-[var(--lsm-bg)] min-h-48">
        <app-top-nav-bar />
      </div>
    `,
  }),
};
