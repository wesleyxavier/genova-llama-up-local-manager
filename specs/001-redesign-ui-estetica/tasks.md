# Tasks: Redesign visual da interface (estética)

**Input**: Design documents from `/specs/001-redesign-ui-estetica/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/](./contracts/), [quickstart.md](./quickstart.md)

**Tests**: Incluídos apenas onde a constituição/plan exige (ThemeService unitário, smoke-tests de stories e gates). O backend Rust não recebe lógica nova de domínio — apenas o plugin de window-state (configuração), com gates `cargo test/clippy/fmt` mantidos.

**Organization**: Tasks agrupadas por user story para implementação e teste independentes.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Pode rodar em paralelo (arquivos diferentes, sem dependências pendentes)
- **[Story]**: US1..US5 mapeiam as histórias da spec
- **Caminhos**: projeto single-project — `src/` (Angular) e `src-tauri/` (Rust)

---

## 0. Branch

**Purpose**: Isolamento obrigatório antes de qualquer implementação (regra de worktree).

- [ ] T001 Criar worktree isolado com branch `feature/001-redesign-ui-estetica` a partir de `develop` (skill `openspec-worktree`; caminho `{workspace}/worktrees/feature/001-redesign-ui-estetica`)
- [ ] T002 Rodar baseline no worktree (`npm install`, `npm run typecheck`, `npm run lint`, `npm test`, `cargo test --manifest-path src-tauri/Cargo.toml`) e confirmar ponto de partida verde antes de mudanças

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Fundação de tooling ausente hoje (Material, Storybook, ícones locais, plugin de janela).

- [ ] T003 Instalar `@angular/material@22` e `@angular/cdk@22` como dependências e configurar providers básicos em `src/app/app.config.ts`
- [ ] T004 Instalar Storybook 10 com `@storybook/angular-vite` + `@storybook/addon-a11y` + `@storybook/addon-vitest` (dependências em `package.json`)
- [ ] T005 Configurar catálogo em `.storybook/main.ts` (stories `../src/app/**/*.stories.ts`) e `.storybook/preview.ts` (globals de tema light/dark/system via decorator, backgrounds e a11y)
- [ ] T006 Bundlar Material Icons localmente em `public/fonts/` com `@font-face` em `src/styles.css` e wrapper base (sem CDN — Princípio V)
- [ ] T007 Adicionar scripts npm `storybook`, `storybook:build` e `test:stories` em `package.json` e ajustar `angular.json` se necessário
- [ ] T008 [P] Adicionar `tauri-plugin-window-state` v2 em `src-tauri/Cargo.toml`, registrar o plugin em `src-tauri/src/lib.rs` e habilitar `window-state:default` em `src-tauri/capabilities/default.json`
- [ ] T009 Rodar gates cargo (`cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`) após o plugin e confirmar backend inalterado funcionalmente

**Checkpoint**: Tooling instalado; backend com persistência de janela; nada de UI alterado ainda.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Tokens, tema e primitivos do design system — bloqueiam TODAS as user stories.

**⚠️ CRITICAL**: Nenhuma história começa antes desta fase completa.

- [ ] T010 Definir tokens `--lsm-*` (light/dark sob `:root[data-theme]`), mapeamento `--color-*` do Tailwind `@theme` e `--mat-sys-*` do Material em `src/styles.css`, conforme [contracts/design-tokens.md](./contracts/design-tokens.md) e `data-model.md` DesignTokens (inclui `color-scheme` e `@media (prefers-reduced-motion)`)
- [ ] T011 Implementar `ThemeService` em `src/app/services/theme.service.ts` com signals: `ThemePreference.mode` (`light|dark|system`, persistido em `localStorage` `lsm.theme`, fallback `system`) e `ThemePreference.resolved` derivado de `matchMedia` (ver `data-model.md` ThemePreference)
- [ ] T012 Escrever testes unitários do `ThemeService` em `src/app/tests/theme.service.spec.ts` cobrindo persistência, fallback de valor inválido (`ThemePreference.mode` → `system`) e mudança de `prefers-color-scheme`
- [ ] T013 [P] Criar primitivo `app-action-button` em `src/app/ui/action-button.component.ts` com os 8 estados de `data-model.md` ComponentState e story co-localizada `action-button.stories.ts`
- [ ] T014 [P] Criar primitivo `app-status-pill` em `src/app/ui/status-pill.component.ts` implementando o mapa `data-model.md` StatusVisual (rótulo PT-BR + token por status) e story com os 6 status
- [ ] T015 [P] Criar primitivo `app-metric-bar` em `src/app/ui/metric-bar.component.ts` (`role="meter"`, tons normal/warning/error/muted, valor "—") e story
- [ ] T016 [P] Criar primitivo `app-icon` em `src/app/ui/icon.component.ts` (união fechada de ícones, `aria-hidden`/`role="img"`, fonte local) e story
- [ ] T017 [P] Criar primitivo `app-empty-state` em `src/app/ui/empty-state.component.ts` e story
- [ ] T018 Configurar os smoke-tests do addon-vitest para todas as stories (render nos temas claro e escuro + axe sem violações) e validar com `npm run storybook:build` e `npm run test:stories`
- [ ] T019 Integrar tema na aplicação: toggle na titlebar (`data-testid="theme-toggle"`, `aria-label` PT-BR) em `src/app/app.component.ts` e providers de animação/tema em `src/app/app.config.ts`

**Checkpoint**: Fundação pronta — tokens aplicáveis, tema alternável/persistente, catálogo com smoke-tests verdes.

---

## Phase 3: User Story 1 — Cards de instância com status legível (Priority: P1) 🎯 MVP

**Goal**: Operador entende o estado de cada instância em segundos e aciona as ações do card sem ambiguidade.

**Independent Test**: Exibir um perfil parado e um ativo lado a lado e verificar status, porta, modelo, tempo ativo e ação principal identificáveis sem ler textos detalhados (quickstart Cenário 1).

### Implementation for User Story 1

- [ ] T020 [US1] Redesenhar os cards de instância em `src/app/components/instance-panel.component.ts` usando `app-status-pill` e tokens: status + rótulo (`data-model.md` StatusVisual), porta, modelo (.gguf), tempo ativo `HH:MM:SS` e data/hora de ativação (FR-001/FR-002/FR-005), preservando `data-testid` `instance-card-*`, `instance-status-*`, `instance-uptime-*`
- [ ] T021 [US1] Implementar cabeçalho da tela (contagem ativas/paradas, "Atualizar", "Configurar / Novo perfil") e ações do card (Ativar/Parar refletindo estado com disabled em `stopping`, Shell, Editar, Copiar URL, Testar) com rótulos acessíveis em `src/app/components/instance-panel.component.ts` (FR-003/FR-004/FR-006)
- [ ] T022 [US1] Anunciar mudanças de status a leitores de tela com `aria-live`/`LiveAnnouncer` do CDK em `src/app/components/instance-panel.component.ts` (FR-013, `data-model.md` StatusVisual)
- [ ] T023 [US1] Tratar nomes/modelos longos (truncamento sem sobrepor controles, nome completo acessível) em `src/app/components/instance-panel.component.ts` e remover cores hardcoded restantes do arquivo
- [ ] T024 [US1] Criar stories da tela Instâncias (parado, ativo, reiniciando, erro) em `src/app/components/instance-panel.stories.ts` e validar smoke/axe nos dois temas
- [ ] T025 [US1] Commit e push do grupo US1 na branch da feature

**Checkpoint**: MVP entregável — tela Instâncias redesenhada, testável isoladamente.

---

## Phase 4: User Story 2 — Painel de recursos de GPU e sistema (Priority: P2)

**Goal**: Operador vê VRAM usada/total/livre, reserva de 2 GB, RAM, CPU e portas em uso, decidindo ativações com confiança.

**Independent Test**: Simular folga suficiente, folga insuficiente e leitura indisponível de VRAM e verificar o estado correspondente sem ambiguidade (quickstart Cenário 2).

### Implementation for User Story 2

- [ ] T026 [US2] Redesenhar `src/app/components/gpu-status-bar.component.ts` como painel de recursos usando `app-metric-bar`: VRAM usada/total com percentual, VRAM livre real, reserva mínima de contexto (2 GB), RAM e CPU (FR-007)
- [ ] T027 [US2] Implementar estado de VRAM indisponível com erro explícito ("ativações GPU bloqueadas", sem valores inventados) e tom de atenção com rótulo textual quando headroom baixo em `src/app/components/gpu-status-bar.component.ts` (FR-007, `data-model.md` ComponentState `error`)
- [ ] T028 [US2] Renomear "Port Pool" para "Portas em uso" (PT-BR) no painel e remover o bloco "Status Cluster" em `src/app/components/nav-sidebar.component.ts`, mantendo as 4 seções com item ativo destacado (FR-018/FR-020/FR-024)
- [ ] T029 [US2] Criar stories do painel de recursos (3 cenários de VRAM) em `src/app/components/gpu-status-bar.stories.ts` e validar smoke/axe nos dois temas
- [ ] T030 [US2] Commit e push do grupo US2 na branch da feature

**Checkpoint**: US1 e US2 independentes e funcionais.

---

## Phase 5: User Story 3 — Sistema de design com temas claro e escuro (Priority: P2)

**Goal**: Todas as telas compartilham os mesmos tokens/estados e o usuário alterna tema com persistência.

**Independent Test**: Alternar temas e verificar botões, cards, campos e badges com aparência idêntica entre telas; fechar/reabrir mantém a preferência (quickstart Cenário 3).

### Implementation for User Story 3

- [ ] T031 [US3] Substituir cores hardcoded por classes/tokens em `src/app/components/alert-banner.component.ts`, `profiles-view.component.ts`, `settings-view.component.ts`, `shell-view.component.ts` e no toast de `src/app/app.component.ts` (FR-008/FR-010)
- [ ] T032 [US3] Migrar `src/app/components/profile-editor-modal.component.ts` para `MatDialog` (data/afterClosed tipados), preservando campos, validações, textos PT-BR e `data-testid`
- [ ] T033 [US3] Migrar `src/app/components/orphan-recovery-modal.component.ts` e `src/app/components/close-confirm-modal.component.ts` para `MatDialog` com focus trap, `Esc` e retorno de foco ao acionador
- [ ] T034 [US3] Padronizar os 8 estados de `data-model.md` ComponentState (normal, hover, focus-visible, active, disabled, error, loading, empty) nos componentes restantes e criar stories de estado nos primitivos
- [ ] T035 [US3] Validar persistência de tema entre sessões (teste + quickstart Cenário 3.3/3.4) e ausência de flash no boot via atributo inicial em `src/index.html`
- [ ] T036 [US3] Commit e push do grupo US3 na branch da feature

**Checkpoint**: Design system aplicado; temas 100% funcionais e persistentes.

---

## Phase 6: User Story 4 — Acessibilidade e navegação por teclado (Priority: P2)

**Goal**: Todas as ações operáveis por teclado, foco visível, contraste AA e anúncios de status.

**Independent Test**: Executar todas as ações de um card apenas com Tab/Shift+Tab/Enter/Espaço com foco visível; axe sem violações nos dois temas (quickstart Cenário 4).

### Implementation for User Story 4

- [ ] T037 [US4] Garantir ordem de foco lógica e anel `focus-visible` consistente em todas as telas (`src/app/components/*.component.ts`, `src/styles.css`) (FR-012)
- [ ] T038 [US4] Completar rótulos acessíveis: `aria-label` em controles de ícone, `role`/`aria-current` na navegação e live regions consistentes para `data-model.md` StatusVisual (FR-013)
- [ ] T039 [US4] Rodar auditoria axe em todas as stories nos dois temas (`npm run test:stories`) e corrigir violações de contraste 4,5:1/3:1 e ARIA nos tokens e componentes (FR-011, SC-002)
- [ ] T040 [US4] Executar checklist manual de teclado + leitor de tela (Narrator) conforme quickstart Cenário 4 e registrar resultado
- [ ] T041 [US4] Aplicar `prefers-reduced-motion`: zerar `--lsm-duration-*` e desativar animações não funcionais em `src/styles.css` e componentes (FR-017)
- [ ] T042 [US4] Commit e push do grupo US4 na branch da feature

**Checkpoint**: SC-002 e SC-003 verificáveis; acessibilidade auditada.

---

## Phase 7: User Story 5 — Consistência nas demais telas (Priority: P3)

**Goal**: Perfis, Terminal e logs e Configurações usam o mesmo sistema visual, incluindo shell monoespaçado.

**Independent Test**: Abrir cada tela e verificar mesmos componentes, tokens e estados da tela Instâncias (quickstart Cenário 5).

### Implementation for User Story 5

- [ ] T043 [P] [US5] Redesenhar `src/app/components/profiles-view.component.ts` com o design system (cards/lista, estados empty/loading/error, ações PT-BR)
- [ ] T044 [P] [US5] Redesenhar `src/app/components/settings-view.component.ts` com `mat-form-field`/toggles tokenizados e textos PT-BR
- [ ] T045 [P] [US5] Redesenhar `src/app/components/shell-view.component.ts`: tipografia `--lsm-font-mono`, níveis INFO/WARN/ERROR legíveis nos dois temas, busca/filtro/exportação preservados (FR-015)
- [ ] T046 [US5] Finalizar titlebar e sidebar conforme referência visual (drag region, botões de janela com `aria-label`, item ativo destacado), sem remover controles nativos de janela (FR-018)
- [ ] T047 [US5] Criar stories de Profiles/Settings/Shell em `src/app/components/*.stories.ts` e validar smoke/axe nos dois temas
- [ ] T048 [US5] Commit e push do grupo US5 na branch da feature

**Checkpoint**: Todas as telas consistentes; SC-005 verificável.

---

## Phase 8: Polish & Cross-Cutting Concerns

**Purpose**: Documentação, validação final e entrega.

- [ ] T049 [P] Atualizar `README.md` (design system, temas, Storybook, scripts novos)
- [ ] T050 [P] Rodar `graphify update .` na raiz do workspace Genova
- [ ] T051 Executar gates completos: `npm run typecheck`, `npm run lint`, `npm test`, `npm run build`, `npm run storybook:build` e `cargo fmt --check && cargo clippy -- -D warnings && cargo test`
- [ ] T052 Executar `npm run test:e2e` (WebdriverIO + fake llama-server) e corrigir regressões preservando todos os `data-testid` (SC-004)
- [ ] T053 Validar [quickstart.md](./quickstart.md) completo (Cenários 1–7), incluindo restauração de janela (window-state) e fluxo close-to-tray
- [ ] T054 Verificação visual manual comparativa antes/depois nos dois temas (SC-007)
- [ ] T055 Commit final + push + abrir PR via MCP (`source: feature/001-redesign-ui-estetica`, `target: develop`)

---

## Dependencies & Execution Order

### Phase Dependencies

- **0. Branch**: sem dependências — primeiro passo obrigatório.
- **Setup (Phase 1)**: depende do branch — instala tooling.
- **Foundational (Phase 2)**: depende do Setup — **bloqueia todas as histórias**.
- **US1 (Phase 3)**: depende da Fase 2. MVP.
- **US2 (Phase 4)**: depende da Fase 2; independente de US1 (painel separado), mas compartilha a tela — executar após US1 para evitar conflito em `instance-panel`/`nav-sidebar`.
- **US3 (Phase 5)**: depende da Fase 2; toca componentes ainda não redesenhados + modais — executar após US2 para evitar conflito em `app.component`/sidebar.
- **US4 (Phase 6)**: depende de US1 (live status) e US3 (modais a11y); cobre todas as telas.
- **US5 (Phase 7)**: depende da Fase 2; concorre com US3 em `profiles/settings/shell` — executar após US3.
- **Polish (Phase 8)**: depende de todas as histórias.

### User Story Dependencies

- **US1 (P1)**: pode começar após a Fase 2 — sem dependência de outras histórias.
- **US2 (P2)**: após Fase 2 + US1 (mesma tela).
- **US3 (P2)**: após Fase 2 + US2 (evita conflito de arquivos).
- **US4 (P2)**: após US1 + US3.
- **US5 (P3)**: após Fase 2 + US3.

### Parallel Opportunities

- Fase 1: T008 (`src-tauri/*`) paralelo a T003–T007 (`package.json`/frontend).
- Fase 2: T013–T017 (5 primitivos, arquivos distintos) totalmente paralelos; T010/T011 sequenciais entre si.
- US5: T043/T044/T045 (telas distintas) paralelos entre si.
- Polish: T049 (README) e T050 (graphify) paralelos.

---

## Parallel Example: Foundational (Phase 2)

```bash
# Após T010/T011/T012, lançar os primitivos juntos:
Task: "Criar app-action-button em src/app/ui/action-button.component.ts + story"
Task: "Criar app-status-pill em src/app/ui/status-pill.component.ts + story"
Task: "Criar app-metric-bar em src/app/ui/metric-bar.component.ts + story"
Task: "Criar app-icon em src/app/ui/icon.component.ts + story"
Task: "Criar app-empty-state em src/app/ui/empty-state.component.ts + story"
```

## Parallel Example: User Story 5

```bash
Task: "Redesenhar profiles-view em src/app/components/profiles-view.component.ts"
Task: "Redesenhar settings-view em src/app/components/settings-view.component.ts"
Task: "Redesenhar shell-view em src/app/components/shell-view.component.ts"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Fases 0–2 (branch, tooling, fundação).
2. US1 (cards de instância legíveis).
3. **PARAR e VALIDAR** com quickstart Cenário 1 + smoke/axe.
4. Demo entregável.

### Incremental Delivery

1. Fundação → base pronta.
2. US1 → MVP validado.
3. US2 → painel de recursos validado.
4. US3 → temas/design system completos.
5. US4 → acessibilidade auditada.
6. US5 → demais telas consistentes.
7. Polish → README, graphify, gates, E2E, PR.

---

## Notes

- [P] = arquivos diferentes, sem dependência pendente.
- Commits por grupo (T025, T030, T036, T042, T048, T055) conforme regra de governança; **nenhum push/PR sem autorização explícita do usuário na sessão**.
- `data-testid` existentes são contrato com o E2E — não renomear.
- Nenhuma task altera regra de negócio (FR-019); qualquer desvio deve parar e reabrir a spec.
