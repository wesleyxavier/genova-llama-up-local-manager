import type { Meta, StoryObj } from '@storybook/angular-vite';
import { argsToTemplate, moduleMetadata } from '@storybook/angular-vite';
import { ActionButtonComponent } from './action-button.component';
import { EmptyStateComponent } from './empty-state.component';

const meta: Meta<EmptyStateComponent> = {
  title: 'UI Primitives/EmptyState',
  component: EmptyStateComponent,
  tags: ['autodocs'],
  decorators: [
    moduleMetadata({
      imports: [ActionButtonComponent],
    }),
  ],
  argTypes: {
    icon: { control: 'text' },
    title: { control: 'text' },
    description: { control: 'text' },
    headingLevel: { control: 'select', options: [2, 3, 4] },
    ctaLabel: { control: 'text' },
  },
  args: {
    icon: 'terminal',
    title: 'Nenhuma linha de log ainda',
    description: 'Ative uma instância para acompanhar a saída em tempo real.',
    headingLevel: 3,
  },
};

export default meta;
type Story = StoryObj<EmptyStateComponent>;

export const Default: Story = {};

export const WithCta: Story = {
  args: {
    icon: 'add_circle_outline',
    title: 'Nenhum perfil configurado',
    description: 'Crie um perfil informando o modelo GGUF e a porta local para começar.',
    ctaLabel: 'Novo perfil',
  },
};

export const WithProjectedActions: Story = {
  args: {
    icon: 'search_off',
    title: 'Nenhum resultado para o filtro',
    description: 'Limpe a busca ou altere o nível de log selecionado.',
  },
  render: (args) => ({
    props: args,
    template: `
      <lsm-empty-state ${argsToTemplate(args)}>
        <lsm-action-button variant="secondary" icon="filter_alt_off">
          Limpar filtros
        </lsm-action-button>
      </lsm-empty-state>
    `,
  }),
};
