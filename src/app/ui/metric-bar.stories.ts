import type { Meta, StoryObj } from '@storybook/angular-vite';
import { MetricBarComponent } from './metric-bar.component';

const meta: Meta<MetricBarComponent> = {
  title: 'UI Primitives/MetricBar',
  component: MetricBarComponent,
  tags: ['autodocs'],
  args: {
    label: 'VRAM',
    totalLabel: '14,2 / 24,0 GB',
    segments: [
      { label: 'Sistema', ratio: 0.08, colorToken: '--lsm-ink-muted' },
      { label: 'Principal (Qwen3-32B)', ratio: 0.44, colorToken: '--lsm-primary' },
      { label: 'Embedding', ratio: 0.07, colorToken: '--lsm-status-active' },
    ],
  },
};

export default meta;
type Story = StoryObj<MetricBarComponent>;

export const VramUsage: Story = {};

export const RamUsage: Story = {
  args: {
    label: 'RAM do Sistema',
    totalLabel: '26,4 / 64,0 GB',
    segments: [
      { label: 'Sistema', ratio: 0.19, colorToken: '--lsm-ink-muted' },
      { label: 'Instâncias CPU', ratio: 0.22, colorToken: '--lsm-accent-ram' },
    ],
  },
};

export const Empty: Story = {
  args: {
    label: 'VRAM',
    totalLabel: '0,0 / 24,0 GB',
    segments: [
      { label: 'Sistema', ratio: 0, colorToken: '--lsm-ink-muted' },
      { label: 'Instâncias', ratio: 0, colorToken: '--lsm-primary' },
    ],
  },
};

export const FullCapacity: Story = {
  args: {
    label: 'VRAM',
    totalLabel: '23,8 / 24,0 GB',
    segments: [
      { label: 'Sistema', ratio: 0.1, colorToken: '--lsm-ink-muted' },
      { label: 'Principal', ratio: 0.89, colorToken: '--lsm-status-warn' },
    ],
  },
};
