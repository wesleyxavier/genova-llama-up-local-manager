# Contract: Design Tokens (`--lsm-*`)

**Feature**: `001-redesign-ui-estetica` | **Date**: 2026-11-20

Contrato público dos tokens de design. Todos os componentes da aplicação MUST consumir apenas estes
tokens (direto ou via classes Tailwind mapeadas), nunca valores literais de cor/tipografia.

## Escopo e seletores

```css
:root[data-theme="dark"]  { /* conjunto escuro (padrão inicial) */ }
:root[data-theme="light"] { /* conjunto claro */ }
:root[data-theme="system"] { /* herda a resolução aplicada pelo ThemeService via data-theme */ }
```

- O atributo `data-theme` é aplicado no elemento `<html>` pelo `ThemeService`.
- `color-scheme: dark | light` correspondente MUST ser definido no mesmo seletor.

## Tokens obrigatórios

### Superfícies e elevação

| Token | Dark (referência) | Uso |
|-------|-------------------|-----|
| `--lsm-surface` | `#0b1326` | Fundo da aplicação |
| `--lsm-surface-lowest` | `#060e20` | Poços, canvas de terminal |
| `--lsm-surface-low` | `#131b2e` | Cards, painéis |
| `--lsm-surface-container` | `#171f33` | Controles secundários |
| `--lsm-surface-high` | `#222a3d` | Hover, item ativo da navegação |
| `--lsm-surface-highest` | `#2d3449` | Estados pressionados |
| `--lsm-surface-bright` | `#31394d` | Destaques |

> Valores do tema claro serão derivados invertendo a hierarquia (ex.: `#f7f9ff` família) e
> **validados por axe/contraste**; os nomes são estáveis, os valores finais são definidos na
> implementação sob o gate de contraste.

### Texto e bordas

| Token | Uso | Requisito |
|-------|-----|-----------|
| `--lsm-on-surface` | Texto primário | ≥ 4,5:1 sobre todas as superfícies |
| `--lsm-on-surface-variant` | Texto secundário/rótulos | ≥ 4,5:1 (ajustar até passar) |
| `--lsm-outline` | Bordas interativas/anel de foco | ≥ 3:1 |
| `--lsm-outline-variant` | Divisores decorativos | Sem requisito de texto |

### Marca e semânticas

| Token | Uso |
|-------|-----|
| `--lsm-primary` | Ação primária, links, item ativo |
| `--lsm-primary-container` | Fundo de ação primária (com `--lsm-on-primary-container`) |
| `--lsm-on-primary-container` | Texto sobre ação primária |
| `--lsm-secondary` / `--lsm-secondary-container` | Ênfases secundárias (badge LIVE/informação) |
| `--lsm-tertiary` / `--lsm-tertiary-container` | Sucesso/positivo (VRAM folgada, health ok) |
| `--lsm-success` | Verde semântico |
| `--lsm-warning` | Âmbar semântico (headroom baixo, iniciando) |
| `--lsm-error` | Vermelho semântico |
| `--lsm-info` | Informação (links de telemetria) |

### Status (mapa de `InstanceStatus`)

| Token | Cor | Status |
|-------|-----|--------|
| `--lsm-status-active` | Verde | `active` |
| `--lsm-status-starting` | Âmbar | `starting`, `restarting` |
| `--lsm-status-error` | Vermelho | `error` |
| `--lsm-status-stopped` | Cinza | `stopped` |
| `--lsm-status-stopping` | Âmbar/cinza | `stopping` |

### Tipografia

| Token | Valor/uso |
|-------|-----------|
| `--lsm-font-sans` | `'Inter', 'Segoe UI', system-ui, -apple-system, sans-serif` |
| `--lsm-font-mono` | `'JetBrains Mono', 'Cascadia Code', 'Consolas', monospace` (obrigatório na tela shell) |
| `--lsm-text-xs` … `--lsm-text-2xl` | Escala tipográfica (0.75rem → 1.5rem) |

### Espaçamento, raios, sombras, movimento

| Grupo | Tokens | Regra |
|-------|--------|-------|
| Espaçamento | `--lsm-space-1` … `--lsm-space-8` (4 px → 32 px) | Grade de 4 px |
| Raios | `--lsm-radius-sm` (6 px), `-md` (10 px), `-lg` (14 px), `-xl` (18 px), `-full` (9999 px) | Cards usam `-lg`/`-xl` |
| Sombras | `--lsm-shadow-1`, `--lsm-shadow-2` | Discretas; sem sombra em tema claro além de borda |
| Movimento | `--lsm-duration-fast` (120 ms), `--lsm-duration-normal` (200 ms) | `@media (prefers-reduced-motion: reduce) { :root { --lsm-duration-fast: 0ms; --lsm-duration-normal: 0ms; } }` |

## Mapeamento para Angular Material (`--mat-sys-*`)

Somente o subconjunto usado pelos componentes adotados (button, dialog, form-field, tooltip,
slide-toggle, select, icon). Exemplo:

```css
:root[data-theme="dark"] {
  --mat-sys-primary: var(--lsm-primary);
  --mat-sys-on-primary: var(--lsm-on-primary-container);
  --mat-sys-surface: var(--lsm-surface-low);
  --mat-sys-on-surface: var(--lsm-on-surface);
  --mat-sys-error: var(--lsm-error);
  /* ...demais tokens usados*/
}
```

## Integração com Tailwind (`@theme`)

Os tokens `--color-*` do Tailwind MUST apontar para os tokens `--lsm-*`, permitindo classes
utilitárias token-based (`bg-surface`, `text-on-surface`, `border-outline`, `bg-status-active`):

```css
@theme {
  --color-surface: var(--lsm-surface);
  --color-surface-low: var(--lsm-surface-low);
  --color-on-surface: var(--lsm-on-surface);
  --color-primary: var(--lsm-primary);
  /* ... */
}
```

## Regras de conformidade

1. Proibido valor literal de cor em componentes (`bg-[#xxxxxx]` é violação).
2. Novo token só entra neste contrato com justificativa; token sem uso é removido.
3. Todo par de contraste novo passa por axe nos dois temas antes do merge.
4. A tela Terminal e logs usa exclusivamente `--lsm-font-mono` para conteúdo de log.
5. Nenhum token ou fonte pode depender de rede (offline — Princípio V).
