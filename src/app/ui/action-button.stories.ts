import type { Meta, StoryObj } from '@storybook/angular-vite';
import { argsToTemplate } from '@storybook/angular-vite';
import { ActionButtonComponent } from './action-button.component';

const meta: Meta<ActionButtonComponent> = {
  title: 'UI Primitives/ActionButton',
  component: ActionButtonComponent,
  tags: ['autodocs'],
  argTypes: {
    variant: {
      control: 'select',
      options: ['primary', 'secondary', 'danger', 'ghost'],
    },
    iconOnly: { control: 'boolean' },
    disabled: { control: 'boolean' },
    icon: { control: 'text' },
    ariaLabel: { control: 'text' },
  },
  args: {
    variant: 'primary',
    iconOnly: false,
    disabled: false,
    icon: 'play_arrow',
  },
  render: (args) => ({
    props: args,
    template: `<lsm-action-button ${argsToTemplate(args)}>Ativar</lsm-action-button>`,
  }),
};

export default meta;
type Story = StoryObj<ActionButtonComponent>;

export const Primary: Story = {
  args: { variant: 'primary', icon: 'play_arrow' },
};

export const Secondary: Story = {
  args: { variant: 'secondary', icon: 'edit' },
  render: (args) => ({
    props: args,
    template: `<lsm-action-button ${argsToTemplate(args)}>Editar perfil</lsm-action-button>`,
  }),
};

export const Danger: Story = {
  args: { variant: 'danger', icon: 'stop' },
  render: (args) => ({
    props: args,
    template: `<lsm-action-button ${argsToTemplate(args)}>Parar</lsm-action-button>`,
  }),
};

export const Ghost: Story = {
  args: { variant: 'ghost', icon: 'terminal' },
  render: (args) => ({
    props: args,
    template: `<lsm-action-button ${argsToTemplate(args)}>Ver Shell</lsm-action-button>`,
  }),
};

export const IconOnly: Story = {
  args: {
    variant: 'ghost',
    iconOnly: true,
    icon: 'more_horiz',
    ariaLabel: 'Mais ações da instância',
  },
  render: (args) => ({
    props: args,
    template: `<lsm-action-button ${argsToTemplate(args)} />`,
  }),
};

export const Disabled: Story = {
  args: { variant: 'primary', disabled: true, icon: 'save' },
  render: (args) => ({
    props: args,
    template: `<lsm-action-button ${argsToTemplate(args)}>Salvar</lsm-action-button>`,
  }),
};

export const AllVariants: Story = {
  render: () => ({
    template: `
      <div class="flex flex-wrap items-center gap-3 p-4 rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)]">
        <lsm-action-button variant="primary" icon="play_arrow">Ativar</lsm-action-button>
        <lsm-action-button variant="secondary" icon="content_copy">Duplicar</lsm-action-button>
        <lsm-action-button variant="danger" icon="delete">Excluir</lsm-action-button>
        <lsm-action-button variant="ghost" icon="refresh">Atualizar</lsm-action-button>
        <lsm-action-button variant="secondary" [iconOnly]="true" icon="more_vert" ariaLabel="Opções" />
        <lsm-action-button variant="primary" [disabled]="true" icon="save">Desabilitado</lsm-action-button>
      </div>
    `,
  }),
};
