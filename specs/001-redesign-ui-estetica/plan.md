# Implementation Plan: Redesign visual da interface (estética)

**Branch**: `001-redesign-ui-estetica` (branch não criada nesta etapa) | **Date**: 2026-11-20 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/001-redesign-ui-estetica/spec.md`

**Note**: This template is filled in by the `/speckit-plan` command; its definition describes the execution workflow.

## Summary

Redesenhar a apresentação das quatro telas do llama-server-manager (Instâncias, Perfis de
ativação, Terminal e logs, Configurações) usando como inspiração a referência visual
`assets/instancias-referencia.png`, sem alterar nenhuma regra de negócio. O trabalho estabelece um
design system único sobre **Angular Material 22 + CDK** (exigência da Constituição v2.2.0,
Princípio VIII) com **tokens de design em CSS custom properties** para temas claro e escuro,
**Tailwind 4** permanece como camada de utilitários/layout, e componentes próprios (StatusPill,
MetricBar, ActionButton, Icon, EmptyState) garantem os estados visuais completos e a identidade do
mockup. Outras entregas obrigatórias: catálogo **Storybook 10** com smoke-tests, acessibilidade
WCAG 2.1 AA (contraste, teclado, leitores de tela), `prefers-reduced-motion`, ícones Material
bundlados localmente (offline) e persistência de tamanho/posição da janela via
`tauri-plugin-window-state`. O backend Rust não tem mudança de lógica de domínio; o redesign é
100% de apresentação (FR-019).

## Technical Context

**Language/Version**: TypeScript ~6.0 com Angular 22.3 (standalone components + Signals, `strict`); Rust stable (Tauri 2.9); CSS (Tailwind 4.1 + tokens próprios)

**Primary Dependencies**:
- Existentes: `@angular/core` 22.3, `@angular/router`, `@tauri-apps/api` 2.9, Tailwind CSS 4.1, RxJS 7.8
- Novas (frontend): `@angular/material` 22 + `@angular/cdk` 22 (design system base e acessibilidade de overlays/foco); `@storybook/angular-vite` 10.x + `@storybook/addon-a11y` + `@storybook/addon-vitest` (catálogo e smoke-tests); pacote de ícones Material bundlado localmente (sem CDN)
- Novas (backend): `tauri-plugin-window-state` v2 (persistência de tamanho/posição da janela)

**Storage**: Preferência de tema em `localStorage` (chave `lsm.theme` = `light` | `dark` | `system`); configuração existente em JSON sob `%APPDATA%` permanece inalterada; estado da janela persistido pelo plugin do Tauri

**Testing**: Vitest 5 (unitários existentes + smoke-tests de stories via addon-vitest); WebdriverIO 9 + `@wdio/tauri-service` (E2E desktop existentes, `data-testid` preservados); `cargo test`/`clippy`/`fmt` (backend, gate inalterado); auditoria de acessibilidade com `@storybook/addon-a11y` (axe) nos dois temas

**Target Platform**: Desktop Windows 10/11 x64 (Tauri 2, janela única com bandeja do sistema)

**Project Type**: Desktop app (renderer Angular + backend Rust)

**Performance Goals**: atualização do tempo ativo a cada 1 s (já existente, mantida); interações de UI com feedback < 100 ms; sem regressão grosseira do bundle inicial (~305 kB atuais); animações apenas funcionais

**Constraints**: WCAG 2.1 AA (4,5:1 texto normal, 3:1 texto grande/não textual) nos dois temas; 100% offline (fonts/ícones locais, nenhuma requisição externa — Princípio V); renderer sem acesso direto a shell/FS (Princípio VII); Tailwind 4 e Material coexistem sem conflito de reset; largura mínima de janela respeitada; `prefers-reduced-motion` respeitado

**Scale/Scope**: 4 telas; ~11 componentes existentes redesenhados; ~5 primitivos novos de design system; 2 temas (claro/escuro + opção "seguir sistema"); 12 ícones Material no máximo

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Princípio | Gate | Status |
|-----------|------|--------|
| I. Perfis de Ativação | Redesign não altera perfis, validação ou linha de comando (FR-019) | ✅ PASS — apenas apresentação |
| II. Processos/VRAM/Multi-instância | Nenhuma regra de ativação, porta, guarda de VRAM ou reinício muda; painel apenas expõe dados existentes | ✅ PASS — somente leitura de estado |
| III. Test-First backend Rust | Única mudança Rust é registro do plugin oficial de window-state (configuração, sem lógica de domínio própria); gates `cargo test`/`clippy`/`fmt` permanecem verdes | ✅ PASS — sem lógica nova de backend |
| IV. Observabilidade | Tela Terminal e logs mantém monoespaçado, níveis INFO/WARN/ERROR legíveis nos dois temas e tempo ativo `HH:MM:SS` | ✅ PASS — coberto por FR-002/FR-015 |
| V. Local-First/Privacidade | Fontes e ícones bundlados localmente, tema em `localStorage`, nenhuma telemetria ou requisição externa | ✅ PASS — ícones/fonts locais são requisito do plano |
| VI. Integração Windows | Titlebar customizada existente é mantida com controles acessíveis; bandeja e close-to-tray inalterados; tamanho/posição da janela persistidos (novo plugin) | ✅ PASS |
| VII. Execução Segura | Nenhuma capability nova além de `window-state:default` (não privilegiada); renderer segue sem shell/FS direto | ✅ PASS |
| VIII. Design System | **Ponto crítico**: Material + CDK (ausentes hoje) serão instalados com tema customizado; tokens centralizados; estados completos; WCAG AA; Material Icons local; Storybook com smoke-tests; janela persistida | ✅ PASS — todo o trabalho do Princípio VIII está no escopo |

**Gates de merge aplicáveis** (Constituição, seção Quality Gates): `cargo test`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `tsc --noEmit`, lint, testes unitários Vitest, E2E WebdriverIO, Storybook smoke-test de cada componente e verificação visual manual nos temas claro e escuro.

**Veredito pré-Phase 0**: APROVADO — nenhuma violação que exija justificativa em Complexity Tracking. Gaps existentes (Material/Storybook ausentes) são exatamente o escopo desta feature, não violações a justificar.

**Re-check pós-Phase 1**: APROVADO — o design em `data-model.md`, `contracts/` e `quickstart.md` mantém todos os gates acima; nenhuma decisão de design introduz lógica de negócio nova, requisição externa ou capability privilegiada.

## Project Structure

### Documentation (this feature)

```text
specs/001-redesign-ui-estetica/
├── spec.md              # Já existente (/speckit-specify)
├── plan.md              # Este arquivo (/speckit-plan)
├── research.md          # Phase 0 (/speckit-plan)
├── data-model.md        # Phase 1 (/speckit-plan)
├── quickstart.md        # Phase 1 (/speckit-plan)
├── contracts/           # Phase 1 (/speckit-plan)
│   ├── design-tokens.md
│   └── ui-components.md
└── tasks.md             # Phase 2 (/speckit-tasks — NÃO criado aqui)
```

### Source Code (repository root)

```text
src/                                  # Renderer Angular
├── styles.css                        # Tokens de design (light/dark) + Tailwind 4 + reset Material
├── index.html                        # Fontes/icons locais (sem CDN); atributo data-theme inicial
└── app/
    ├── app.component.ts              # Titlebar customizada + shell de layout (redesenhada)
    ├── app.config.ts                 # Providers (animations, tema, Modais)
    ├── components/                   # Telas e componentes existentes (redesenhados)
    │   ├── alert-banner.component.ts
    │   ├── close-confirm-modal.component.ts      # migrado para MatDialog
    │   ├── gpu-status-bar.component.ts           # → painel de recursos
    │   ├── instance-panel.component.ts           # → cards de instância
    │   ├── nav-sidebar.component.ts              # remove "Cluster" (FR-024)
    │   ├── orphan-recovery-modal.component.ts    # migrado para MatDialog
    │   ├── profile-editor-modal.component.ts     # migrado para MatDialog
    │   ├── profiles-view.component.ts
    │   ├── settings-view.component.ts
    │   └── shell-view.component.ts
    ├── ui/                           # NOVO — primitivos do design system
    │   ├── action-button.component.ts
    │   ├── empty-state.component.ts
    │   ├── icon.component.ts
    │   ├── metric-bar.component.ts
    │   └── status-pill.component.ts
    ├── services/
    │   ├── instances.store.ts        # inalterado (estado)
    │   ├── tauri-client.service.ts   # inalterado (IPC)
    │   ├── theme.service.ts          # NOVO — tema claro/escuro/system + persistência
    │   └── uptime-clock.service.ts   # inalterado (tempo ativo 1 s)
    ├── tests/
    │   ├── theme.service.spec.ts     # NOVO
    │   └── ... (specs existentes mantidos)
    └── types/ipc.ts                  # inalterado

.storybook/                           # NOVO — Storybook 10 (angular-vite)
├── main.ts
└── preview.ts                        # decorators de tema claro/escuro + a11y

public/fonts/                         # NOVO — Material Icons (woff2) local, offline

src-tauri/                            # Backend Rust
├── Cargo.toml                        # + tauri-plugin-window-state
├── src/lib.rs                        # registra plugin de window-state
├── capabilities/default.json         # + window-state:default
└── tests/                            # inalterado

e2e/                                  # WebdriverIO — inalterado (data-testid preservados)
```

**Structure Decision**: Mantida a estrutura single-project existente (frontend Angular em `src/` e backend Rust em `src-tauri/`), com três adições: `src/app/ui/` para primitivos do design system, `src/app/services/theme.service.ts` para o tema, e `.storybook/` na raiz para o catálogo. Nenhum componente existente é removido; os modais migram para `MatDialog` mantendo os mesmos seletores/`data-testid` observáveis pelo E2E.

## Complexity Tracking

> Sem violações constitucionais. Nenhuma entrada necessária.
