# Data Model: Redesign visual da interface (estética)

**Feature**: `001-redesign-ui-estetica` | **Date**: 2026-11-20

> Este redesign **não cria dados de negócio novos**. As entidades de domínio existentes
> (`Profile`, `InstanceState`, `VramStatusResponse`, `AppSettings`, etc.) permanecem inalteradas.
> O modelo abaixo descreve apenas as entidades de apresentação introduzidas pelo design system.

---

## Entidades de UI

### ThemePreference

Preferência de tema do usuário.

| Campo | Tipo | Regras |
|-------|------|--------|
| `mode` | `'light' \| 'dark' \| 'system'` | Valor persistido em `localStorage` (`lsm.theme`); ausência ⇒ `system` |
| `resolved` | `'light' \| 'dark'` | Derivado: `mode` quando explícito; senão `matchMedia('(prefers-color-scheme: dark)')` |

**Transições**:

```text
system --(usuário escolhe light)--> light
system --(usuário escolhe dark)--> dark
light|dark --(usuário escolhe system)--> system --(mídia muda)--> resolved muda em runtime
```

**Validação**: valores fora do enum são ignorados e caem para `system` (leitura defensiva do
`localStorage`).

---

### DesignTokens

Conjunto único de tokens de design, materializado como CSS custom properties (`--lsm-*`), com dois
conjuntos de valores (light/dark) sob o seletor `[data-theme]` no `<html>`.

| Grupo | Tokens (prefixo `--lsm-`) | Observações |
|-------|---------------------------|-------------|
| Superfícies | `surface`, `surface-lowest`, `surface-low`, `surface-container`, `surface-high`, `surface-highest`, `surface-bright` | Hierarquia de elevação |
| Texto | `on-surface`, `on-surface-variant` | Contraste AA obrigatório |
| Bordas | `outline`, `outline-variant` | 3:1 para elementos não textuais |
| Marca | `primary`, `primary-container`, `on-primary-container`, `secondary`, `secondary-container`, `tertiary`, `tertiary-container` | Derivados da referência visual, ajustáveis para AA (FR-023) |
| Semânticas | `success`, `warning`, `error`, `info` + variantes `-container` | Mapeadas também para `--mat-sys-*` |
| Status | `status-active`, `status-starting`, `status-error`, `status-stopped`, `status-stopping` | Uso exclusivo em indicadores de status |
| Tipografia | `font-sans`, `font-mono`, `text-xs..2xl` | Mono obrigatório na tela shell (FR-015) |
| Espaçamento | grade de 4 px (`space-1..8`) | Consistência de layout |
| Raios | `radius-sm/md/lg/xl/full` | Cards, pills, modais |
| Sombras | `shadow-1`, `shadow-2` | Elevações discretas |
| Movimento | `duration-fast`, `duration-normal` | Zerados sob `prefers-reduced-motion` |

**Regras**:
- Nenhum valor de cor hardcoded em componentes; todo uso passa por token (FR-010).
- Todo par texto/fundo novo MUST ser validado com contraste ≥ 4,5:1 (normal) ou ≥ 3:1
  (grande/não textual) em ambos os temas (FR-011).
- Tokens do Material (`--mat-sys-*` usados pelos componentes adotados) são mapeados a partir dos
  `--lsm-*` — uma única fonte da verdade.

---

### ComponentState

Estados visuais obrigatórios de todo componente interativo (FR-010).

| Estado | Aparência | Regras |
|--------|-----------|--------|
| `normal` | Token base | — |
| `hover` | Superfície elevada + 1 nível de contraste | Somente ponteiro |
| `focus-visible` | Anel de foco de 2 px com offset, cor `outline`/`primary` | Nunca depender de hover; visível em ambos os temas |
| `active` | Leve compressão/escurecimento | Feedback de clique |
| `disabled` | Opacidade reduzida + cursor `not-allowed` | Texto ainda legível ≥ 3:1 |
| `error` | Borda/texto `error` + ícone + mensagem textual | Não depender só de cor |
| `loading` | Indicador + rótulo textual (`aria-busy`) | Respeitar redução de movimento |
| `empty` | Estado vazio com ícone + texto + ação opcional | Sem lacunas visuais |

**Validação**: smoke-test no Storybook cobre todos os estados de cada primitivo; axe valida
contraste/ARIA.

---

### StatusVisual (mapa de apresentação de `InstanceStatus`)

Puramente de apresentação — o domínio `InstanceStatus` não muda.

| `InstanceStatus` | Rótulo PT-BR | Token de cor | Indicador |
|------------------|--------------|--------------|-----------|
| `stopped` | Parado | `status-stopped` | Círculo cinza |
| `starting` | Iniciando | `status-starting` | Círculo âmbar (pulsante funcional) |
| `active` | Ativo | `status-active` | Círculo verde |
| `restarting` | Reiniciando (tentativa N de 5) | `status-starting` | Círculo âmbar + contador |
| `error` | Erro | `status-error` | Círculo vermelho |
| `stopping` | Encerrando | `status-stopping` | Círculo âmbar/cinza; ações do card desabilitadas |

**Regras**:
- Rótulo textual sempre presente ao lado da cor (FR-005).
- "Offline" (health check sem resposta) é um estado de telemetria exibido no card, distinto de
  "Parado" (processo não iniciado), conforme Edge Cases da spec.
- Mudança de status MUST ser anunciada a leitores de tela (`aria-live`/`LiveAnnouncer`).

---

### Dados de domínio consumidos (inalterados)

Referência apenas; nenhum campo é criado ou alterado por esta feature:

- `InstanceState` (`status`, `port`, `activated_at_epoch_ms`, `restart_attempt`,
  `max_restart_attempts`, `pid`, `telemetry`, `processing_mode`, `reattached`) — alimenta os cards
  e o mapa de status.
- `VramStatusResponse` (`vram`, `vram_error`, `host_stats`) — alimenta o painel de recursos.
- `Profile` (`name`, `model_path`, `extra_args`, etc.) — alimenta nome/modelo/argumentos no card.
- `InstanceTelemetry.tokens_per_sec` — exibido como "Velocidade" apenas quando presente; caso
  contrário "—" (FR-021).
