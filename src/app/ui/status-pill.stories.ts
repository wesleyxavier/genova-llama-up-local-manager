import type { Meta, StoryObj } from '@storybook/angular-vite';
import { StatusPillComponent } from './status-pill.component';

const meta: Meta<StatusPillComponent> = {
  title: 'UI Primitives/StatusPill',
  component: StatusPillComponent,
  tags: ['autodocs'],
  argTypes: {
    label: { control: 'text' },
    tone: {
      control: 'select',
      options: ['neutral', 'active', 'primary', 'warn', 'error'],
    },
    icon: { control: 'text' },
  },
  args: {
    label: 'Ativo',
    tone: 'active',
  },
};

export default meta;
type Story = StoryObj<StatusPillComponent>;

export const Active: Story = {
  args: { label: 'Ativo', tone: 'active' },
};

export const Neutral: Story = {
  args: { label: 'Parado', tone: 'neutral' },
};

export const Primary: Story = {
  args: { label: 'Iniciando', tone: 'primary' },
};

export const Warn: Story = {
  args: { label: 'Reiniciando (2/5)', tone: 'warn' },
};

export const Error: Story = {
  args: { label: 'Erro', tone: 'error' },
};

export const WithCustomIcon: Story = {
  args: { label: '200 OK', tone: 'active', icon: 'check_circle' },
};

export const AllTones: Story = {
  render: () => ({
    template: `
      <div class="flex flex-wrap items-center gap-2.5 p-4 rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)]">
        <lsm-status-pill label="Parado" tone="neutral" />
        <lsm-status-pill label="Iniciando" tone="primary" />
        <lsm-status-pill label="Ativo" tone="active" />
        <lsm-status-pill label="Pouca VRAM" tone="warn" />
        <lsm-status-pill label="Falha permanente" tone="error" />
      </div>
    `,
  }),
};
