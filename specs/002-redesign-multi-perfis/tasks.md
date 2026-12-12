# Tasks: Redesign Visual (Tema Claro) e Multi-Perfis v2.0.0

**Input**: Design documents from `specs/002-redesign-multi-perfis/`
**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)
**Execution Policy**:
- Backend Rust segue **TDD obrigatório** (Princípio III da Constitution v4.0.0): escrever testes falhando antes de implementar.
- Subtarefas isoladas de implementação serão delegadas ao subagente `@agent-minimal-executor` (`C:\Users\User\.agents\agents\agent-minimal-executor.md`), com verificação final dos testes re-executados diretamente na sessão principal.
- **Regra de Autorização**: nenhum `git commit`, `git push` ou criação de PR pode ser executado sem autorização explícita do usuário na conversa atual.

**Format**: `[ID] [P?] [Story?] Description with file path`

---

## 0. Branch

- [x] T000 Criar worktree limpa `worktrees/feature/2.0.0-redesign-multi-perfis` com branch `feature/2.0.0-redesign-multi-perfis` a partir de `develop`, copiar `docs/2.0.0/design/telas-redesign.html` e `docs/2.0.0/prd/redesign-multi-perfis.md`, remover pasta vazia `specs/002-hybrid-schema-amendment`, emendar `.specify/memory/constitution.md` para v4.0.0 e gerar a documentação completa em `specs/002-redesign-multi-perfis/`.

---

## Phase 1: Setup (Dependências, Fontes Offline e Infraestrutura Visual)

**Purpose**: Preparar dependências Rust/Angular, Storybook, persistência de janela e fontes locais 100% offline.

- [ ] T001 Adicionar crates `axum` (HTTP loopback), `tauri-plugin-window-state` e features Win32 de TCP/processo (`Win32_NetworkManagement_IpHelper`, `Win32_Networking_WinSock`) em `src-tauri/Cargo.toml` e registrar o plugin `window_state` em `src-tauri/src/lib.rs` (sem ampliar capabilities inseguras em `src-tauri/capabilities/default.json`).
- [ ] T002 [P] Instalar e configurar `@angular/material`, `@angular/cdk`, Storybook 10 (`.storybook/main.ts`, `.storybook/preview.ts`, `vitest.storybook.config.mts`, scripts `storybook`, `storybook:build`, `test:stories`) em `package.json`.
- [ ] T003 [P] Extrair/bundlar localmente as fontes `Plus Jakarta Sans` (400/500/600/700), `JetBrains Mono` (400/500) e `Material Icons` em `public/fonts/` e validar CSP 100% offline (`font-src 'self'`) em `src-tauri/tauri.conf.json`.
- [ ] T004 [P] Implementar os tokens CSS do tema claro único (`--lsm-*`), `@font-face` locais e overrides do Angular Material conforme `contracts/design-tokens.md` em `src/styles.css` e `src/index.html`.
- [ ] T005 Checkpoint Git (Setup): executar `npm run typecheck` e `cargo check --manifest-path src-tauri/Cargo.toml`; solicitar autorização explícita do usuário antes de `git commit` e `git push`.

---

## Phase 2: Foundational (Contratos Compartilhados e Primitivas UI)

**Purpose**: Estabelecer contratos de tipos e primitivas visuais que desbloqueiam todas as User Stories.

- [ ] T006 [P] Espelhar todos os novos tipos, enums (`ProfileRole`, `ProcessingMode`, `KvCacheType`, `FitMode`, `LoadMode`, `PoolingType`, `MemoryEstimateStatus`), interfaces (`Profile`, `ProfileInput`, `AppSettings`, `MemoryEstimate`, `PortOwnerInfo`, `InstanceMemoryUsage`, `InstanceState`) e `ApiErrorCode` definidos em `data-model.md` e `contracts/tauri-ipc.md` em `src/app/types/ipc.ts`.
- [ ] T007 [P] Atualizar `src/app/services/tauri-client.service.ts` expondo os novos comandos (`estimate_profile_memory`, `inspect_port_owner`, `suggest_next_port`, `increase_context_and_restart`) e a assinatura atualizada de `start_instance(profileId, forceReplacePrincipal)`.
- [ ] T008 [P] Criar primitivas reutilizáveis do design system em tema claro (`action-button`, `status-pill`, `metric-bar`, `empty-state`, `icon`) e suas respectivas stories (`*.stories.ts`) conforme `contracts/ui-components.md` em `src/app/ui/`.
- [ ] T009 Checkpoint Git (Foundational): executar `npm run typecheck`, `npm run lint` e `npm run test:stories`; solicitar autorização explícita do usuário antes de `git commit` e `git push`.

---

## Phase 3: User Story 1 - Perfis Multi-Função, Modo Híbrido MoE e Migração de Schema v2 (Priority: P1) 🎯 MVP

**Goal**: Reproduzir 100% das flags dos perfis de referência (Gemma 4 MTP, Qwen 3.6 Híbrido, Julia-1 BF16, Embedding v5-nano) via campos dedicados com migração segura `v1 → v2` e executável global.

**Independent Test**: Testes unitários Rust validam migração `v1 → v2`, `RESERVED_FLAGS`, portas padrão por função (`11435`/`11436`/`11437`), validação de arquivos/campos e montagem exata do vetor de argumentos para os 4 perfis de referência.

### Tests for User Story 1 (TDD obrigatório — escrever antes de implementar)

- [ ] T010 [P] [US1] Escrever testes unitários TDD de validação de campos (`Profile.role`, `Profile.slug`, `Profile.processing_mode`, `Profile.moe_cache_mib`, `Profile.draft_model_path`, `Profile.spec_draft_n_max`, `Profile.mmproj_path`, `Profile.context_size`, `Profile.parallel`, `Profile.fit`, `Profile.batch_size`, `Profile.ubatch_size`, `Profile.cache_type_k`, `Profile.cache_type_v`, `Profile.reasoning_budget`, `Profile.reasoning_preserve`, `Profile.temp`, `Profile.top_p`, `Profile.top_k`, `Profile.threads`, `Profile.seed`, `Profile.load_mode`, `Profile.alias`, `Profile.pooling`, `Profile.host`, `Profile.allow_network_exposure`, `Profile.port`, `Profile.extra_args` conforme `data-model.md`), `RESERVED_FLAGS` completo e montagem exata dos comandos Gemma 4 MTP, Qwen 3.6 Híbrido, Julia-1 BF16 e Embedding v5-nano em `src-tauri/src/domain/profile.rs`.
- [ ] T011 [P] [US1] Escrever testes unitários TDD de `AppSettings` v2 (`AppSettings.schema_version`, `AppSettings.global_executable_path`, `AppSettings.vram_context_reserve_bytes`, `AppSettings.vram_tolerance_bytes`, `AppSettings.local_api_enabled`, `AppSettings.local_api_port`, `AppSettings.startup_timeout_secs`, `AppSettings.max_shell_log_bytes`, `AppSettings.max_rotated_files` conforme `data-model.md`) e de `migrate_config_json` (`v1 → v2`, extração de `--cache-type-k`/`--cache-type-v` e flags reservadas de `extra_args`, promoção de executável global comum, geração de `slug`) em `src-tauri/src/domain/config.rs`.

### Implementation for User Story 1

- [ ] T012 [US1] Implementar `ProfileRole`, `ProcessingMode::Hybrid`, `KvCacheType`, `FitMode`, `LoadMode`, `PoolingType`, `RESERVED_FLAGS` v2, geração de `Profile.slug`, resolução de `Profile.executable_path` com fallback para `AppSettings.global_executable_path`, validação completa e `build_command_preview` / vetor de argumentos (citando todas as restrições de `Profile.*` em `data-model.md`) em `src-tauri/src/domain/profile.rs`.
- [ ] T013 [US1] Implementar `CURRENT_SCHEMA_VERSION = 2`, novos `ApiErrorCode` (`PORT_IN_USE_EXTERNAL`, `RAM_INSUFFICIENT`, `PRINCIPAL_ALREADY_ACTIVE`, `LOCAL_API_BIND_FAILED`), `AppSettings` v2 (`AppSettings.*` em `data-model.md`) e migração `v1 → v2` em `migrate_config_json` em `src-tauri/src/domain/config.rs`.
- [ ] T014 [US1] Atualizar CRUD de perfis, sugestão de próxima porta livre por `Profile.role` (`11435`/`11436`/`11437`), `CanonicalConfigKey` e uso do executável global no spawn em `src-tauri/src/app/instance_manager.rs` e expor `suggest_next_port` em `src-tauri/src/app/commands.rs` + `src-tauri/src/lib.rs`.
- [ ] T015 [US1] Checkpoint Git (US1): executar `cargo test --manifest-path src-tauri/Cargo.toml`, `cargo fmt --check` e `cargo clippy -- -D warnings`; solicitar autorização explícita do usuário antes de `git commit` e `git push`.

---

## Phase 4: User Story 2 - Estimativa VRAM/RAM, Porta Externa, Troca de Principal e Julia Automática (Priority: P1)

**Goal**: Calcular estimativa calibrada de VRAM (aviso não-bloqueante com reserva 2 GB − tolerância 500 MB) e guarda de RAM, detectar processo externo na porta via Win32, implementar troca exclusiva de Principal, auto-subida/auto-reassunção de perfis `start_with_app` e aumento seguro de contexto.

**Independent Test**: Testes unitários e de integração (`fake_llama_server`) validam estimativa VRAM (< 1 GB erro no Gemma), aviso âmbar sem bloqueio (inclusive em falha NVML), bloqueio por `RAM_INSUFFICIENT`, detecção `PORT_IN_USE_EXTERNAL`, troca de Principal (`PRINCIPAL_ALREADY_ACTIVE` → `force_replace_principal = true`), auto-subida/auto-reassunção de `start_with_app` e `increase_context_and_restart`.

### Tests for User Story 2 (TDD obrigatório — escrever antes de implementar)

- [ ] T016 [P] [US2] Escrever testes unitários TDD do parser de cabeçalho GGUF e do estimador `MemoryEstimate` (`MemoryEstimate.vram_total_bytes`, `MemoryEstimate.vram_kv_cache_bytes`, `MemoryEstimate.ram_total_bytes`, `MemoryEstimate.effective_vram_reserve_bytes`, `MemoryEstimate.vram_deficit_bytes`, `MemoryEstimate.ram_deficit_bytes`, `MemoryEstimate.status` conforme `data-model.md`) cobrindo GPU, CPU, Híbrido MoE, reserva 2 GB − tolerância 500 MB (aviso não-bloqueante), falha NVML (aviso) e `RAM_INSUFFICIENT` em `src-tauri/src/domain/memory_estimator.rs`.
- [ ] T017 [P] [US2] Escrever testes de integração TDD no ciclo de vida cobrindo troca exclusiva de Principal (sem derrubar atual se o novo falhar validação), alerta `vram_blocked` não-bloqueante, bloqueio `PORT_IN_USE_EXTERNAL` com `PortOwnerProbe` mockado, bloqueio `RAM_INSUFFICIENT`, auto-subida/auto-reassunção de `Profile.start_with_app` e `increase_context_and_restart` em `src-tauri/tests/instance_lifecycle_it.rs`.

### Implementation for User Story 2

- [ ] T018 [P] [US2] Implementar `src-tauri/src/domain/memory_estimator.rs` (leitura leve de cabeçalho GGUF + fórmula calibrada VRAM/RAM por modo + `MemoryEstimate` conforme `data-model.md`) e exportar módulo em `src-tauri/src/domain/mod.rs`.
- [ ] T019 [P] [US2] Implementar trait `PortOwnerProbe` e implementação Win32 (`GetExtendedTcpTable` + `QueryFullProcessImageNameW`, zero `netstat`/shell) retornando `PortOwnerInfo` (`data-model.md`) em `src-tauri/src/infra/port_probe.rs`.
- [ ] T020 [P] [US2] Estender `HostSystemStats` (`sys_ram_free_bytes`), `InstanceMemoryUsage` e leitura NVML/RAM por PID (com fallback para estimativa da instância ativa) em `src-tauri/src/domain/vram.rs` e `src-tauri/src/infra/nvml_vram.rs`.
- [ ] T021 [US2] Integrar `memory_estimator`, `PortOwnerProbe`, troca exclusiva de Principal (`force_replace_principal`), emissão de alerta `vram_blocked` (aviso), bloqueio `RAM_INSUFFICIENT`, auto-subida e auto-reassunção silenciosa de perfis `Profile.start_with_app` (`data-model.md`), e `increase_context_and_restart` em `src-tauri/src/app/instance_manager.rs`, `src-tauri/src/app/events.rs`, `src-tauri/src/app/commands.rs` e `src-tauri/src/lib.rs`.
- [ ] T022 [US2] Corrigir pendência #1 de sincronização automática da bandeja diretamente em `src-tauri/src/app/events.rs` e atualizar `src-tauri/src/app/tray.rs` para exibir VRAM e RAM em linhas separadas no menu e tooltip, com lista plana de perfis sem agrupar por função.
- [ ] T023 [US2] Checkpoint Git (US2): executar `cargo test --manifest-path src-tauri/Cargo.toml`, `cargo fmt --check` e `cargo clippy -- -D warnings`; solicitar autorização explícita do usuário antes de `git commit` e `git push`.

---

## Phase 5: User Story 4 - Tela de Logs Fluida sob Rajada e Classificação W/E (Priority: P2)

**Goal**: Corrigir classificação de avisos `W` vs erros `E` no backend Rust e eliminar congelamento da tela Logs no frontend via lotes por quadro (`requestAnimationFrame`), buffer circular e `CdkVirtualScrollViewport` com pausa ao rolar.

**Independent Test**: Testes Rust confirmam 0% de linhas `W` como erro; testes Vitest confirmam batching rAF, buffer circular, pausa ao rolar com contador e "Voltar ao vivo" sob rajada de > 500 linhas/s.

### Tests for User Story 4 (TDD obrigatório no backend + Vitest no frontend)

- [ ] T024 [P] [US4] Escrever testes unitários TDD com amostras reais do `llama.cpp` (`W ...`, `load: control-looking token`, `E ...`, `CONTEXT_LIMIT_EXCEEDED`) garantindo `W` → `LogLevel::Warn` e `E` → `LogLevel::Error` em `src-tauri/src/domain/log_classifier.rs`.
- [ ] T025 [P] [US4] Escrever testes Vitest para fila em lotes (`requestAnimationFrame`), buffer circular limitado e pausa ao rolar + contador de linhas novas em `src/app/tests/shell-logs-batching.spec.ts`.

### Implementation for User Story 4

- [ ] T026 [US4] Corrigir `infer_level` e `classify_line` para distinguir avisos `W`/`WARN`/`warning` de erros reais `E`/`ERROR` mesmo em `stderr` em `src-tauri/src/domain/log_classifier.rs`.
- [ ] T027 [US4] Refatorar ingestão de `instance:shell-line` no `InstancesStore` para fila mutável + flush em lote por quadro (`requestAnimationFrame`) com buffer circular configurável (sem truncar disco) em `src/app/services/instances.store.ts`.
- [ ] T028 [US4] Implementar a nova tela `Logs` em tema claro (modos `Individual`/`Split`/`Unificada`, abas por instância com porta e ponto de status, filtros em 1 linha, `CdkVirtualScrollViewport`, destaque âmbar `AVISO` e vermelho `ERRO`, rodapé `Pausado ao rolar · N linhas novas` + `Voltar ao vivo`, `Copiar`/`Exportar .log`/`Limpar`) e story `src/app/components/shell-view.stories.ts` em `src/app/components/shell-view.component.ts`.
- [ ] T029 [US4] Checkpoint Git (US4): executar `cargo test`, `npm run typecheck`, `npm run lint` e `npm run test`; solicitar autorização explícita do usuário antes de `git commit` e `git push`.

---

## Phase 6: User Story 3 - Redesign Visual Completo (Tema Claro Único, Navegação Superior e Telas) (Priority: P1)

**Goal**: Entregar todas as telas e modais em tema claro único fiéis a `docs/2.0.0/design/telas-redesign.html` com acessibilidade WCAG 2.1 AA, responsividade (< 720 px), atributos `data-testid` preservados e stories Storybook.

**Independent Test**: Storybook renderiza todas as telas e estados no tema claro sem erros (`npm run test:stories`), `npm run lint` e `npm run typecheck` passam, e E2E desktop valida navegação, criação/edição de perfis, troca de Principal e modais.

### Implementation for User Story 3

- [ ] T030 [P] [US3] Criar `src/app/components/top-nav-bar.component.ts` (substituindo `nav-sidebar.component.ts`): barra de título própria com marca, 4 abas (`Instâncias`, `Perfis`, `Logs LIVE`, `Configurações`), selo `DAEMON ATIVO`/`PRONTO`, chip `VRAM X / Y GB`, controles minimizar/maximizar/fechar, áreas arrastáveis, colapso responsivo < 720 px, navegação por teclado/ARIA e story `top-nav-bar.stories.ts`; atualizar layout raiz em `src/app/app.component.ts`.
- [ ] T031 [P] [US3] Atualizar `src/app/components/gpu-status-bar.component.ts` e `gpu-status-bar.stories.ts` com cabeçalho GPU (nome, VRAM total, temp, nota `reserva X GB (aviso, não bloqueia)`), barra VRAM segmentada (`Sistema` + cada instância), barra RAM segmentada (`Sistema` + cada instância) e chips de `Portas` ativas.
- [ ] T032 [US3] Refatorar `src/app/components/instance-panel.component.ts` e `instance-panel.stories.ts` para lista compacta de linhas ordenadas (`principal` → `embedding` → `auxiliary`), cobrindo os 7 estados do mockup (Parado, Porta ocupada externa, Iniciando com progresso, Ativo com detalhe expansível + `Copiar URL`/`Testar`, Reiniciando inline com `Pular backoff`/`Pausar`, Erro inline com `Resetar e tentar novamente`/`Limpar falha`/`Ver Shell`, Encerrando), badge âmbar `Pouca VRAM (aviso)`, ação primária única (`Ativar`/`Parar`), `Reiniciar` + `Limpar KV Cache` apenas quando ativa e menu `...` acessível.
- [ ] T033 [US3] Refatorar `src/app/components/profiles-view.component.ts` (removendo duplicação de `profile-editor-modal.component.ts`) e `profiles-view.stories.ts`: seletor superior + `Duplicar` + `Novo perfil` + menu `...` (`Restaurar padrão` única vez), seções (`Identificação` com `role`/`start_with_app`/`porta`, `Onde roda` GPU/CPU/Híbrido + MoE, `Arquivos` modelo/draft/mmproj + link executável global/alterar, `Contexto e memória`, `Geração` ou `Embedding` condicional com dica model card, `Servidor` host/exposição, `Avançado` recolhido), painel lateral sticky `Estimativa de memória` (chamando `estimate_profile_memory`) + `Linha de comando`, e rodapé (`Excluir perfil`, `Salvar e ativar`, `Salvar`).
- [ ] T034 [P] [US3] Refatorar `src/app/components/settings-view.component.ts` e `settings-view.stories.ts` com layout 2 colunas fiel ao mockup (`Executável do llama-server`, `Janela e inicialização`, `Memória e ciclo de vida` com reserva + tolerância MB + timeout + aviso honesto sobre remanescentes, `Dados e logs`; coluna direita `API local` com exemplos/checkbox/porta, `Sem telemetria`, `Informações da build`, `Backup`) mantendo salvamento explícito (`Salvar alterações`).
- [ ] T035 [P] [US3] Criar `src/app/components/switch-principal-modal.component.ts` ("Trocar para {perfil}?" → `Parar e ativar` / `Cancelar`) e atualizar `alert-banner.component.ts` (`vram_blocked` + `increase_context_and_restart`), `close-confirm-modal.component.ts`, `orphan-recovery-modal.component.ts` e aviso rápido (toast `URL copiada`) para o tema claro e acessibilidade ARIA em `src/app/components/`.
- [ ] T036 [US3] Integrar estados de troca de Principal, ordenação de linhas, estimativa em tempo real e toast no `src/app/services/instances.store.ts` e adicionar testes Vitest correspondentes em `src/app/tests/`.
- [ ] T037 [US3] Checkpoint Git (US3): executar `npm run typecheck`, `npm run lint`, `npm run test` e `npm run test:stories`; solicitar autorização explícita do usuário antes de `git commit` e `git push`.

---

## Phase 7: User Story 5 - API HTTP Local Opt-In em Loopback (Priority: P2)

**Goal**: Disponibilizar servidor HTTP estritamente em `127.0.0.1:{local_api_port}` (opt-in nas Configurações) para consultar status e iniciar/parar/trocar modelos diretamente sem modal.

**Independent Test**: Testes de integração HTTP Rust (em porta dinâmica `127.0.0.1:0`) cobrem `GET /status`, `GET /status/{slug}`, `POST /start/{slug}` (incluindo troca direta de Principal sem modal e preservação do atual em erro), `POST /stop/{slug}`, `404`/`409`/`422` e liga/desliga dinâmico ao atualizar `AppSettings`.

### Tests for User Story 5 (TDD obrigatório — escrever antes de implementar)

- [ ] T038 [P] [US5] Escrever testes de integração TDD da API HTTP local cobrindo resolução de `slug`/alias (`julia`, `principal`, ambiguidade `409`), `GET /status`, `GET /status/{slug}`, `POST /start/{slug}` com troca direta de Principal, `POST /stop/{slug}`, códigos de erro (`404`/`409`/`422`) e shutdown limpo em `src-tauri/tests/local_api_it.rs`.

### Implementation for User Story 5

- [ ] T039 [US5] Implementar servidor HTTP `axum` vinculado exclusivamente a `127.0.0.1` com controle de ciclo de vida (start/stop/reload de porta) conforme `contracts/local-api.md` em `src-tauri/src/app/local_api.rs` e registrar módulo em `src-tauri/src/app/mod.rs`.
- [ ] T040 [US5] Conectar `LocalApiServer` ao bootstrap em `src-tauri/src/lib.rs` e ao comando `update_settings` em `src-tauri/src/app/commands.rs` (retornando `LOCAL_API_BIND_FAILED` se a porta estiver ocupada, sem travar o app).
- [ ] T041 [US5] Checkpoint Git (US5): executar `cargo test --manifest-path src-tauri/Cargo.toml`, `cargo fmt --check` e `cargo clippy -- -D warnings`; solicitar autorização explícita do usuário antes de `git commit` e `git push`.

---

## Phase 8: Testes Completos, Acessibilidade, E2E e Polish

**Purpose**: Garantir qualidade end-to-end, acessibilidade WCAG 2.1 AA, zero cores hexadecimais literais em templates e todos os quality gates verdes.

- [ ] T042 [P] Auditar todos os componentes em `src/app/` para eliminar cores hexadecimais literais nos templates, garantir atributos `aria-*`/`role`/foco visível/navegação por teclado (Princípio VIII) e confirmar preservação dos `data-testid` documentados em `contracts/ui-components.md`.
- [ ] T043 Atualizar contratos canônicos (`specs/001-llama-server-manager/contracts/tauri-ipc.md`) e adaptar a suíte E2E desktop em `e2e/` para o novo layout (menu superior, linhas de instância, editor com seletor, modal de troca Principal).
- [ ] T044 Executar bateria completa de testes e quality gates diretamente na sessão atual: `cargo test --manifest-path src-tauri/Cargo.toml`, `cargo fmt --manifest-path src-tauri/Cargo.toml --check`, `cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings`, `npm run typecheck`, `npm run lint`, `npm run test`, `npm run test:stories`, `npm run storybook:build` e `npm run test:e2e`.

---

## Phase 9: Pré-PR (Documentação, Memória e Sincronização com `develop`)

- [ ] T045 [P] Atualizar `README.md` (corrigindo caminho `src/PROJETOS/DESIGN/` para o caminho atual, documentando v2.0.0, multi-perfis, API local, Storybook e estrutura `docs/2.0.0/`).
- [ ] T046 [P] Atualizar `AGENTS.md` com arquitetura final v2.0.0, remover pendência #1 (bandeja sincronizada) e #5 (`vram_blocked`) resolvidas, e atualizar estado do projeto.
- [ ] T047 Registrar decisões arquiteturais e achados relevantes da v2.0.0 no `MemoryGraph` (`project:llama-server-manager`) em formato STE-100.
- [ ] T048 Executar `git fetch`, `git merge origin/develop` na branch `feature/2.0.0-redesign-multi-perfis`, resolver eventuais conflitos, atualizar grafo (`graphify update .` se aplicável) e re-executar todos os testes de verificação (T044) confirmando resultado verde.

---

## Phase 10: Final (Commit Final, Push e PR)

- [ ] T049 Solicitar autorização explícita do usuário na conversa atual para `git commit` final, `git push -u origin feature/2.0.0-redesign-multi-perfis` e criação de Pull Request de `feature/2.0.0-redesign-multi-perfis` para `develop` (somente após confirmação direta e todos os testes verdes).

---

## Dependencies & Execution Order

- **Phase 0 (Branch)**: Concluída (`worktrees/feature/2.0.0-redesign-multi-perfis`).
- **Phase 1 (Setup)** → **Phase 2 (Foundational)** → desbloqueiam US1–US5.
- **US1 (P1)** → **US2 (P1)** (backend perfis → memória/orquestração/bandeja) → **US4 (P2)** e **US3 (P1)** (logs e telas UI) → **US5 (P2)** (API local sobre `InstanceManager`).
- **Phase 8 (Testes/E2E)** → **Phase 9 (Pré-PR)** → **Phase 10 (Final PR)**.

## Notes

- **MVP recomendado**: Phases 1–4 + Phase 6 (US1 + US2 + US3) já entregam perfis de referência sem scripts, estimativa calibrada, troca de Principal, Julia automática, tema claro único e bandeja sincronizada; US4 (Logs) e US5 (API local) fecham a v2.0.0 completa.
- **Delegação com `@agent-minimal-executor`**: cada tarefa isolada (T001–T043) pode ser despachada em escopo cirúrgico ao subagente `@agent-minimal-executor`, seguida de validação independente dos testes na sessão principal antes de cada checkpoint.
