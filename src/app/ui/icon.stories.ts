import type { Meta, StoryObj } from '@storybook/angular-vite';
import { IconComponent } from './icon.component';

const meta: Meta<IconComponent> = {
  title: 'UI Primitives/Icon',
  component: IconComponent,
  tags: ['autodocs'],
  argTypes: {
    name: { control: 'text' },
    size: { control: { type: 'number', min: 12, max: 48, step: 2 } },
    ariaLabel: { control: 'text' },
  },
  args: {
    name: 'memory',
    size: 20,
  },
};

export default meta;
type Story = StoryObj<IconComponent>;

export const Default: Story = {};

export const Sizes: Story = {
  render: () => ({
    template: `
      <div class="flex items-center gap-4 text-[var(--lsm-ink-primary)]">
        <lsm-icon name="play_arrow" [size]="16" />
        <lsm-icon name="play_arrow" [size]="20" />
        <lsm-icon name="play_arrow" [size]="24" />
        <lsm-icon name="play_arrow" [size]="32" />
      </div>
    `,
  }),
};

export const SemanticTones: Story = {
  render: () => ({
    template: `
      <div class="flex items-center gap-4 p-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)]">
        <lsm-icon name="check_circle" class="text-[var(--lsm-status-active)]" ariaLabel="Ativo" />
        <lsm-icon name="autorenew" class="text-[var(--lsm-primary)]" ariaLabel="Iniciando" />
        <lsm-icon name="warning" class="text-[var(--lsm-status-warn)]" ariaLabel="Aviso" />
        <lsm-icon name="error" class="text-[var(--lsm-status-error)]" ariaLabel="Erro" />
      </div>
    `,
  }),
};
