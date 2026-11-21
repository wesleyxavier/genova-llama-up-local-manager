# Contract: Componentes do Design System (`src/app/ui/`)

**Feature**: `001-redesign-ui-estetica` | **Date**: 2026-11-20

Contrato dos primitivos compartilhados. Todos são Standalone Components com `ChangeDetectionStrategy.OnPush`,
API por `input()`/`output()` (Signals) e estilos derivados exclusivamente dos tokens `--lsm-*`.
Cada componente MUST ter ao menos uma story no Storybook cobrindo os estados abaixo e um
smoke-test nos temas claro e escuro.

## `app-status-pill`

Badge de status de instância.

| Item | Contrato |
|------|----------|
| Inputs | `status: InstanceStatus` (obrigatório), `restartAttempt?: number`, `maxAttempts?: number`, `size?: 'sm' \| 'md'` |
| Saída visual | Círculo indicador + rótulo textual PT-BR (`Parado`, `Iniciando`, `Ativo`, `Reiniciando (N de M)`, `Erro`, `Encerrando`) |
| A11y | `role="status"` + texto sempre visível; mudanças anunciadas pela tela que o contém (`aria-live="polite"`) |
| Tokens | `--lsm-status-*`, `--lsm-on-surface` |
| Estados | normal (todos os 6 status) |
| Test-id | Repassa `data-testid` ao host (`instance-status-<profile_id>` preservado pela tela) |

## `app-metric-bar`

Barra de uso proporcional (VRAM, RAM, contexto).

| Item | Contrato |
|------|----------|
| Inputs | `value: number` (0–100), `label: string`, `detail?: string`, `tone?: 'normal' \| 'warning' \| 'error' \| 'muted'` |
| A11y | `role="meter"` com `aria-valuenow/min/max` e `aria-label`; cor nunca é o único sinal (rótulo textual de estado) |
| Tokens | `--lsm-tertiary` (normal), `--lsm-warning`, `--lsm-error`, `--lsm-surface-high` (trilho) |
| Estados | normal, warning, error, valor indisponível ("—") |
| Motion | transição de largura com `--lsm-duration-normal`; zerada com redução de movimento |

## `app-action-button`

Botão padrão de todas as telas.

| Item | Contrato |
|------|----------|
| Inputs | `variant?: 'primary' \| 'secondary' \| 'ghost' \| 'danger'`, `size?: 'sm' \| 'md'`, `disabled?: boolean`, `loading?: boolean`, `icon?: string` |
| Outputs | `pressed: void` |
| A11y | `<button type="button">` nativo; `aria-busy` quando `loading`; anel de foco visível; rótulo textual ou `aria-label` |
| Estados | normal, hover, focus-visible, active, disabled, loading (todos obrigatórios — FR-010) |
| Tokens | `--lsm-primary*`, `--lsm-surface-*`, `--lsm-error`, `--lsm-outline` |

## `app-icon`

Wrapper do conjunto Material Icons.

| Item | Contrato |
|------|----------|
| Inputs | `name: IconName` (união fechada de até 12 nomes), `size?: 'sm' \| 'md' \| 'lg'`, `label?: string` |
| A11y | Decorativo: `aria-hidden="true"`; informativo: `role="img"` + `aria-label` |
| Fonte | `public/fonts/material-icons.woff2` local (`@font-face`) — sem CDN |
| Regra | Significado nunca depende apenas de cor (FR-016) |

## `app-empty-state`

Estado vazio padronizado.

| Item | Contrato |
|------|----------|
| Inputs | `icon: IconName`, `title: string`, `description?: string` |
| A11y | Título como `role="heading"` nível 3; descrição associada |
| Uso | Listas/grades sem itens (perfis vazios, shell sem linhas, buscas sem resultado) |

## Migrações de modais (comportamento observável preservado)

| Modal atual | Migração | Contrato preservado |
|-------------|----------|---------------------|
| `profile-editor-modal` | `MatDialog` (`data: { profile?: Profile }`, `afterClosed(): ProfileInput \| null`) | Mesmos campos/validações de UI, textos PT-BR, fluxo salvar/cancelar |
| `orphan-recovery-modal` | `MatDialog` (`data: OrphanInstanceInfo[]`) | Mesmas ações (encerrar/reassumir), `data-testid` mantidos |
| `close-confirm-modal` | `MatDialog` | Mesmos botões/ações; fecha com Esc e retorna foco ao elemento anterior |

**Regras gerais de a11y (válidas para todos):**
- Todo controle operável por teclado com ordem de foco lógica (FR-012).
- `LiveAnnouncer` (CDK) anuncia mudanças de status (`Ativo`, `Erro`, reinícios) — FR-013.
- Nenhum componente introduz acesso direto a shell/FS ou chamadas de rede (Princípios V/VII).
- Nenhum componente altera regras de negócio (FR-019): apenas apresentação de dados existentes.
