# Contrato de Design Tokens — Tema Claro Único v2.0.0

**Fonte visual**: `docs/2.0.0/design/telas-redesign.html` (Constitution v4.0.0, Princípio VIII).
**Regra**: todos os componentes Angular e overrides do Angular Material MUST consumir `--lsm-*`; zero cores hexadecimais literais em templates.

---

## 1. Superfícies e Bordas

| Token | Valor | Uso |
| --- | --- | --- |
| `--lsm-bg` | `#F6F5FB` | Fundo principal da janela (`body`) |
| `--lsm-surface` | `#FFFFFF` | Cartões, cabeçalho de barra, painéis, modais |
| `--lsm-surface-subtle` | `#EFECFA` | Chips, botões secundários, hover de abas, inputs preenchidos |
| `--lsm-surface-hover` | `#E4E0F6` | Hover de botões secundários |
| `--lsm-border-subtle` | `#E9E6F4` | Borda de cartões e divisores |
| `--lsm-border-chip` | `#E6E3F2` | Borda de chips e badges neutros |
| `--lsm-border-control` | `#D3CFE6` | Borda de botões secundários e inputs |
| `--lsm-shadow-card` | `0 1px 2px rgba(16, 24, 40, .04), 0 4px 12px rgba(16, 24, 40, .04)` | Elevação suave de cartões |

## 2. Tipografia e Texto

| Token | Valor | Uso |
| --- | --- | --- |
| `--lsm-font-sans` | `'Plus Jakarta Sans', system-ui, -apple-system, sans-serif` | UI geral (bundlada em `public/fonts/`) |
| `--lsm-font-mono` | `'JetBrains Mono', ui-monospace, monospace` | Portas, PIDs, logs, telemetria, linha de comando (bundlada em `public/fonts/`) |
| `--lsm-ink-primary` | `#1A2230` | Títulos, nomes de perfis, texto principal |
| `--lsm-ink-secondary` | `#5B6676` | Rótulos, subtítulos, abas inativas |
| `--lsm-ink-tertiary` | `#3F4A5A` | Texto dentro de chips e metadados |
| `--lsm-ink-muted` | `#8A94A3` | Estado parado, barra do sistema |

## 3. Marca e Acentos

| Token | Valor | Uso |
| --- | --- | --- |
| `--lsm-primary` | `#4B3FC4` | Botão primário (`Ativar`, `Salvar`, `Novo perfil`), aba ativa indicator, segmento VRAM da instância |
| `--lsm-primary-hover` | `#3D32A8` | Hover do botão primário |
| `--lsm-on-primary` | `#FFFFFF` | Texto sobre botão primário |
| `--lsm-accent-ram` | `#7C4DDB` | Segmento RAM da instância ativa |

## 4. Estados Semânticos (Contraste WCAG 2.1 AA ≥ 4.5:1)

| Token | Valor | Uso |
| --- | --- | --- |
| `--lsm-status-active` | `#0B7A52` | Exclusivo para estado ativo (`Ativo`, `DAEMON ATIVO`, `LIVE`, `200 OK`) |
| `--lsm-status-starting` | `#4B3FC4` | Estado `Iniciando` e barra de progresso |
| `--lsm-status-warn` | `#8A5200` | Texto de avisos (`Pouca VRAM`, `Reiniciando`, `Estouro de contexto`, linhas `AVISO`) |
| `--lsm-status-warn-bg` | `#FDF4E3` | Fundo suave de banners/badges âmbar e linhas `AVISO` |
| `--lsm-status-warn-border` | `#F0D9B0` | Borda de banners/badges âmbar |
| `--lsm-status-error` | `#A31F1F` | Texto de erros (`Erro`, `Falha permanente`, botão destrutivo, linhas `ERRO`) |
| `--lsm-status-error-bg` | `#FCECEC` | Fundo suave de linhas `ERRO` e alertas críticos |
| `--lsm-status-error-border` | `#F2C6C6` | Borda de alertas de erro |
| `--lsm-status-stopped` | `#8A94A3` | Indicador vazado `Parado` |
| `--lsm-status-stopping` | `#5B6676` | Estado `Encerrando...` |

## 5. Raios e Espaçamentos

| Token | Valor | Uso |
| --- | --- | --- |
| `--lsm-radius-card` | `16px` | Cartões e modais |
| `--lsm-radius-control` | `8px` | Botões, abas, inputs |
| `--lsm-radius-chip` | `6px` | Chips de função, modo e portas |
| `--lsm-control-height` | `40px` | Altura mínima de botões e controles interativos |
| `--lsm-breakpoint-compact` | `720px` | Colapso do menu superior e empilhamento em coluna única |
