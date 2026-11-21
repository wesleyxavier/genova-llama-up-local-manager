---

description: "Actionable, dependency-ordered task list for Llama Server Manager (Angular 22 + Tauri 2 + E2E)"
---

# Tasks: Llama Server Manager

**Input**: Design documents from `specs/001-llama-server-manager/`
**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md), [tauri-ipc.md](./contracts/tauri-ipc.md), [quickstart.md](./quickstart.md)

**Tests**: ObrigatÃ³rios no backend Rust por determinaÃ§Ã£o da ConstituiÃ§Ã£o v2.1.0 (PrincÃ­pio III â€” TDD: escrever testes primeiro, garantir que falhem e entÃ£o implementar), alÃ©m de testes unitÃ¡rios no frontend Angular 22 (`ng test` com Vitest) e **suÃ­te E2E Desktop completa** no Windows (`WebdriverIO` + `@wdio/tauri-service` + `fake_llama_server`).

**Organization**: Tarefas organizadas em fluxo contÃ­nuo de entrega completa (sem recorte reduzido de MVP), agrupadas por fase tÃ©cnica e User Stories (`US1`â€“`US6`) em ordem de prioridade (`P1` â†’ `P2` â†’ `P3`), alinhadas Ã s 11 telas do sistema visual `Fluent Telemetry`, **Angular 22** (standalone components + Signals + zoneless) e Ã s regras da `constitution.md` v2.1.0.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Pode rodar em paralelo (arquivos distintos, sem dependÃªncia de tarefa incompleta)
- **[Story]**: RÃ³tulo da histÃ³ria (`[US1]`..`[US6]`) presente apenas nas fases de histÃ³rias de usuÃ¡rio
- Todos os caminhos sÃ£o relativos Ã  raiz do repositÃ³rio (`src/`, `src-tauri/`, `e2e/`)

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Inicializar o projeto Tauri 2.x + Angular 22 + TypeScript + Rust, design tokens `Fluent Telemetry`, ferramentas de qualidade e harness E2E.

- [X] T001 Create Tauri 2.x + Angular 22 project skeleton (`angular.json`, `package.json`, `tsconfig.json`, `tsconfig.app.json`, `tsconfig.spec.json`, `src/main.ts`, `src/index.html`, `src/app/app.config.ts`, `src-tauri/`, `e2e/`) and root ignore files (`.gitignore`, `.graphifyignore`) per [plan.md](./plan.md) (requires `Node >= 22.22.0`)
- [X] T002 Configure Rust dependencies (`tauri` with `tray-icon`, `tauri-plugin-dialog`, `tauri-plugin-notification`, `tauri-plugin-autostart`, `tokio`, `serde`, `serde_json`, `reqwest` with `no_proxy`, `nvml-wrapper`, `sysinfo`, `zip`, `windows-sys`, `chrono`, `uuid`, `tracing`) in `src-tauri/Cargo.toml`
- [X] T003 [P] Configure Angular 22 zoneless + TypeScript `6.0+` strict mode, ESLint, Vitest (`ng test` runner), `@wdio/tauri-service` E2E runner, and `Fluent Telemetry` dark design tokens (`#0b1326`, `#131b2e`, `#38bdf8`, `#56e5a9`, `#ffb4ab`, `Inter`, `JetBrains Mono`) in `angular.json`, `tsconfig.json`, `package.json`, `e2e/wdio.conf.ts`, and `src/styles.css`
- [X] T004 [P] Configure Tauri 2 Angular dev/build integration (`beforeDevCommand: "npm run start"`, `devUrl: "http://localhost:4200"`, `beforeBuildCommand: "npm run build"`, `frontendDist: "../dist/llama-server-manager/browser"`) and minimal capabilities (`core:default`, `dialog:default`, `notification:default`, `autostart:allow-enable`, `autostart:allow-disable`, `autostart:allow-is-enabled`; zero `fs` or `shell` permissions) in `src-tauri/tauri.conf.json` and `src-tauri/capabilities/default.json`
- [X] T005 [P] Configure Rust formatting and strict clippy settings in `src-tauri/rustfmt.toml` and `src-tauri/src/lib.rs`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Infraestrutura compartilhada obrigatÃ³ria antes das User Stories (domÃ­nio base, persistÃªncia atÃ´mica, adaptadores Win32/NVML/`sysinfo`/HTTP local, binÃ¡rio `fake_llama_server` completo, ponte IPC Angular 22 e shell de navegaÃ§Ã£o `Fluent Telemetry`).

**âš ï¸ CRITICAL**: Nenhuma User Story deve comeÃ§ar antes de concluir esta fase.

- [X] T006 Write failing unit tests for `AppSettings` defaults, floor constraints (`AppSettings.schema_version`, `AppSettings.autostart_enabled`, `AppSettings.minimize_to_tray_on_close`, `AppSettings.max_shell_log_bytes`, `AppSettings.max_rotated_files`, `AppSettings.startup_timeout_secs`, `AppSettings.vram_context_reserve_bytes` in `data-model.md`), and schema migration backup in `src-tauri/src/domain/config.rs`
- [X] T007 Implement `AppSettings`, `ApiError` contract variants from `contracts/tauri-ipc.md`, and schema migration logic in `src-tauri/src/domain/config.rs` and `src-tauri/src/domain/mod.rs`
- [X] T008 Implement atomic JSON storage (`write temp + rename`), `.bak` pre-migration backup for `config.json`, and `%APPDATA%\LlamaServerManager\` path resolver in `src-tauri/src/infra/storage.rs`
- [X] T009 [P] Define `VramProvider` trait and implement `NvmlVramProvider` (VRAM `total/used/free`, GPU temperature, NVIDIA driver version via `System32\nvml.dll` and `NVSMI\nvml.dll`) plus `HostSystemStats` collector via `sysinfo` in `src-tauri/src/domain/vram.rs` and `src-tauri/src/infra/nvml_vram.rs`
- [X] T010 [P] Define `PortChecker` trait and implement `TcpPortChecker` (loopback and bound host check) in `src-tauri/src/infra/port_probe.rs`
- [X] T011 [P] Define `HealthProbe` trait and implement local `HttpHealthProbe` (`GET /health`, `GET /metrics`, `GET /slots`, `POST /slots/{id}?action=erase` on `127.0.0.1:<port>` with `no_proxy` and `1s` timeout) in `src-tauri/src/infra/health_probe.rs`
- [X] T012 Implement Windows process launcher (`CREATE_NO_WINDOW`, direct arg vector without shell), Job Object wrapper (`CreateJobObjectW`, `AssignProcessToJobObject`, `TerminateJobObject` without `KILL_ON_JOB_CLOSE`), and `GetProcessTimes` creation-time reader in `src-tauri/src/infra/process_win.rs`
- [X] T013 [P] Create `fake_llama_server` test binary simulating `/health` (`503 loading` â†’ `200 ok`), `/metrics`, `/slots`, `POST /slots/0?action=erase`, stdout/stderr lines, context-limit errors, and crash exit codes in `src-tauri/tests/bin/fake_llama_server.rs` and `src-tauri/Cargo.toml`
- [X] T014 [P] Define typed TypeScript IPC models (`Profile`, `ProcessingMode`, `InstanceState`, `InstanceTelemetry`, `HostSystemStats`, `VramSnapshot`, `ShellLine`, `AppAlert`, `AppSettings`, `ApiError`) in `src/app/types/ipc.ts` and injectable `TauriClientService` over `invoke`/`listen` in `src/app/services/tauri-client.service.ts`
- [X] T015 [P] Build `Fluent Telemetry` Angular 22 standalone shell (custom titlebar, collapsible left `NavSidebarComponent`: `InstÃ¢ncias`, `Perfis de AtivaÃ§Ã£o`, `Terminal & Logs`, `ConfiguraÃ§Ãµes`, plus bottom cluster offline & `12.0G` VRAM footer) in `src/app/app.component.ts` and `src/app/components/nav-sidebar.component.ts`

**Checkpoint**: Infraestrutura validada (`cargo test` dos testes de config/storage passa; janela Tauri + Angular 22 abre com navegaÃ§Ã£o `Fluent Telemetry`).

---

## Phase 3: User Story 1 - Ativar o servidor com o perfil padrÃ£o (Priority: P1)

**Goal**: UsuÃ¡rio informa `llama-server.exe` e `.gguf`, ativa o perfil padrÃ£o com 1 clique, acompanha status `iniciando` â†’ `ativo` (via `/health`), data/hora de ativaÃ§Ã£o, relÃ³gio `HH:MM:SS`, telemetria local (`t/s`, `TTFT`, `slots`) e controles de teste/cÃ³pia de endpoint e `Parar` sem Ã³rfÃ£os.

**Independent Test**: Configurar executÃ¡vel + modelo no perfil padrÃ£o, clicar em `Ativar`, confirmar `/health` `200 ok`, observar data/hora, relÃ³gio `HH:MM:SS` e telemetria local, acionar `TEST`, clicar em `Parar` e confirmar zero processos `llama-server` ativos.

### Tests for User Story 1 (TDD â€” Red First) âš ï¸

- [X] T016 [P] [US1] Write failing unit tests for factory default `Profile` (`Profile.id`, `Profile.is_default`, `Profile.processing_mode`, `Profile.context_size`, `Profile.threads`, `Profile.flash_attention`, `Profile.host`, `Profile.port` per `data-model.md`), file-existence validation (`Profile.executable_path`, `Profile.model_path`), `restore_default_profile`, and arg list builder (`-ngl 999` vs `-ngl 0`, `--metrics`) in `src-tauri/src/domain/profile.rs`
- [X] T017 [P] [US1] Write failing integration test for `start_instance` (`Stopped` â†’ `Starting` â†’ `Active` via `/health` `200 ok`), Prometheus `/metrics` + `/slots` parsing (`InstanceTelemetry`), `test_instance_health`, startup timeout failure, and `stop_instance` killing process tree using `fake_llama_server` in `src-tauri/tests/instance_lifecycle_it.rs`
- [X] T018 [P] [US1] Write failing Angular Vitest unit test for `UptimeClockService` ensuring `HH:MM:SS` formatting and zero drift against `activated_at_epoch_ms` in `src/app/tests/uptime-clock.service.spec.ts`

### Implementation for User Story 1

- [X] T019 [US1] Implement `Profile`, factory default constructor/restorer, path & field validation, and argument vector builder (`CommandPreview`) in `src-tauri/src/domain/profile.rs`
- [X] T020 [US1] Implement typed Tauri event emitter (`instance:state-changed`, `vram:updated`, `telemetry:updated`) in `src-tauri/src/app/events.rs`
- [X] T021 [US1] Implement core `InstanceManager` lifecycle (`Stopped`, `Starting`, `Active`, `Stopping`, `Error` per `InstanceState.status` in `data-model.md`), `/health` polling loop with `AppSettings.startup_timeout_secs`, periodic local `/metrics` + `/slots` telemetry loop, `test_instance_health`, and manual `stop_instance` Job Object termination in `src-tauri/src/app/instance_manager.rs`
- [X] T022 [US1] Implement US1 Tauri commands (`list_profiles`, `restore_default_profile`, `preview_profile_command`, `list_instances`, `start_instance`, `stop_instance`, `restart_instance`, `test_instance_health`, `get_vram_status`) in `src-tauri/src/app/commands.rs` and register them in `src-tauri/src/lib.rs`
- [X] T023 [P] [US1] Implement Angular Signals `UptimeClockService` (`Date.now() - activated_at_epoch_ms`) and event-driven `InstancesStore` in `src/app/services/uptime-clock.service.ts` and `src/app/services/instances.store.ts`
- [X] T024 [US1] Build standalone `InstancePanelComponent` dashboard view (cards with model/profile title, PID, status badge, `/health` `200 OK`, `activated_at_utc`, `HH:MM:SS` uptime, `t/s` & slots telemetry, endpoint copy + `TEST` button, Start/Stop/Restart buttons, and initial setup prompt for `llama-server.exe` + `.gguf` via native dialog) in `src/app/components/instance-panel.component.ts`

**Checkpoint**: US1 completa â€” ativaÃ§Ã£o padrÃ£o, saÃºde `/health`, telemetria local, relÃ³gio e parada limpa testÃ¡veis ponta a ponta.

---

## Phase 4: User Story 2 - Acompanhar o servidor pela tela "shell" e ser alertado sobre erros (Priority: P1)

**Goal**: Cada servidor tem sua tela "shell" somente leitura (com abas individuais, **Modo Split Multi-Console** e **VisÃ£o Unificada / Cluster Combinado**), exibindo `stdout`/`stderr` em tempo real (< 1 s), busca, filtros (`Todos/Info/Avisos/Erros`, `stdout/stderr`, `timestamps`), cÃ³pia/exportaÃ§Ã£o e classificaÃ§Ã£o de erros com destaque prioritÃ¡rio para **estouro de limite de contexto**, atalho de ajuste `-c` e limpeza de KV cache (`action=erase`).

**Independent Test**: Ativar instÃ¢ncia com `-c` pequeno, abrir sua tela "shell", emitir erro de contexto no `fake_llama_server` (ou servidor real) e verificar alerta destacado em â‰¤ 2 s, aÃ§Ãµes rÃ¡pidas (`Aumentar Contexto (-c) e Reiniciar`, `Limpar KV Cache`), alternÃ¢ncia entre aba Ãºnica / Split / Unificada, filtros, cÃ³pia e exportaÃ§Ã£o.

### Tests for User Story 2 (TDD â€” Red First) âš ï¸

- [X] T025 [P] [US2] Write failing unit tests for `classify_line` covering `ShellLine.error_category` (`ContextLimitExceeded` priority, `OutOfMemory`, `ModelLoadFailed`, `PortInUse`, `ProcessExited` in `data-model.md`) and `ShellLine.level` / `AppAlert.kind` generation using real `llama-server` log samples in `src-tauri/src/domain/log_classifier.rs`
- [X] T026 [P] [US2] Write failing unit tests for per-instance rolling shell log file persistence capped at `AppSettings.max_shell_log_bytes` and `AppSettings.max_rotated_files` in `src-tauri/src/infra/storage.rs`
- [X] T027 [P] [US2] Write failing integration test verifying `stdout`/`stderr` streaming events (`instance:shell-line`), `ContextLimitExceeded` `alert:triggered` emission, `erase_slot_kv_cache`, and `increase_context_and_restart` using `fake_llama_server` in `src-tauri/tests/instance_lifecycle_it.rs`

### Implementation for User Story 2

- [X] T028 [US2] Implement `classify_line` (`ShellLine.stream`, `ShellLine.level`, `ShellLine.error_category`) and actionable `AppAlert` (`AppAlert.kind`) builder in `src-tauri/src/domain/log_classifier.rs`
- [X] T029 [US2] Implement rolling per-instance log storage (`logs/<profile_id>.log`, rotation up to `AppSettings.max_rotated_files`), history loader, clear, and plain-text export in `src-tauri/src/infra/storage.rs`
- [X] T030 [US2] Wire async `stdout`/`stderr` `BufReader` tasks in `InstanceManager` emitting `instance:shell-line` and `alert:triggered` events, plus `erase_slot_kv_cache` and `increase_context_and_restart` handlers in `src-tauri/src/app/instance_manager.rs` and `src-tauri/src/app/events.rs`
- [X] T031 [US2] Implement shell/alert Tauri commands (`get_shell_history`, `clear_shell_history`, `export_shell_logs`, `acknowledge_alert`, `erase_slot_kv_cache`, `increase_context_and_restart`) in `src-tauri/src/app/commands.rs`
- [X] T032 [P] [US2] Build standalone `AlertBannerComponent` (high-visibility banner for `ContextLimitExceeded` and errors, showing instance name, port, timestamp, `-c` increase + restart quick action, `Ajustar Perfil`, and `Limpar KV Cache`) in `src/app/components/alert-banner.component.ts`
- [X] T033 [US2] Build standalone `ShellViewComponent` terminal-style read-only screen (per-instance tabs, `Modo Split` side-by-side multi-console, `VisÃ£o Unificada` multiplexed stream, `AUTOSCROLL` toggle, text search, level filter pills `Todos/Info/Avisos/Erros`, `stdout/stderr/timestamps` toggles, Copy, Clear, and Export via Save dialog) in `src/app/components/shell-view.component.ts`

**Checkpoint**: US1 + US2 completas â€” tela "shell" multi-modo, telemetria e alerta prioritÃ¡rio de estouro de contexto operacionais.

---

## Phase 5: User Story 3 - RecuperaÃ§Ã£o automÃ¡tica quando o servidor cai (Priority: P1)

**Goal**: Se um servidor ativo cai inesperadamente, o app tenta reiniciar automaticamente atÃ© 5 vezes (mostrando `tentativa N de 5`, backoff `2sâ†’4sâ†’8sâ†’16sâ†’32s` e controles de `Pular Backoff`, `Pausar Auto-Restart` e `ForÃ§ar ReinÃ­cio`), zera o contador ao voltar para `ativo` e marca `erro` (`5 de 5`) avisando o usuÃ¡rio se todas falharem (com aÃ§Ãµes `Limpar Falha e Desbloquear` / `Resetar e Tentar Novamente`).

**Independent Test**: Matar o processo `fake_llama_server` externamente e confirmar reinÃ­cio automÃ¡tico atÃ© voltar a `ativo`; testar `skip_restart_backoff` e `toggle_auto_restart_pause`; forÃ§ar erro persistente e confirmar parada apÃ³s 5 tentativas com status `erro`, alerta e desbloqueio manual.

### Tests for User Story 3 (TDD â€” Red First) âš ï¸

- [X] T034 [P] [US3] Write failing integration tests for auto-restart recovery (`InstanceState.restart_attempt` `1..=5`, `InstanceState.max_restart_attempts = 5` per `data-model.md`): crash â†’ recovery resets attempt counter; `skip_restart_backoff` and `toggle_auto_restart_pause`; 5 consecutive failures â†’ `Error` + `restart_exhausted` alert + `clear_instance_error`; manual stop never triggers restart in `src-tauri/tests/instance_lifecycle_it.rs`

### Implementation for User Story 3

- [X] T035 [US3] Implement crash detection (`child.wait()` + `last_exit_code`), system shell line logging, 5-attempt backoff supervisor (`2s, 4s, 8s, 16s, 32s`) re-checking port and VRAM before each retry, plus `skip_restart_backoff`, `toggle_auto_restart_pause`, and `clear_instance_error` in `src-tauri/src/app/instance_manager.rs` and `src-tauri/src/app/commands.rs`
- [X] T036 [US3] Emit `restart_exhausted` `AppAlert` and build Angular controls for `reiniciando (tentativa N de 5)` (`Pular Backoff`, `Pausar Auto-Restart`, `Abortar`) and `Falha Permanente (5/5)` (`Limpar Falha e Desbloquear`, `Resetar e Tentar Novamente`) in `src-tauri/src/app/events.rs` and `src/app/components/instance-panel.component.ts`

**Checkpoint**: Todas as histÃ³rias `P1` (`US1`, `US2`, `US3`) completas e verificÃ¡veis por testes automatizados.

---

## Phase 6: User Story 4 - Criar perfis customizados (Priority: P2)

**Goal**: UsuÃ¡rio cria, duplica, renomeia, edita e exclui perfis customizados (impedindo exclusÃ£o do padrÃ£o), alternando exclusivamente entre `GPU` (`-ngl 999`) e `Somente CPU` (`-ngl 0`), configurando parÃ¢metros dedicados (`-c`, `Threads -t`, `Flash Attention`, `--host`, `--port`, `extra_args`) e vendo a linha de comando final atualizada antes de salvar ou ativar.

**Independent Test**: Duplicar o perfil padrÃ£o, alternar entre `GPU` e `Somente CPU`, ajustar `-c`, `-t`, `--flash-attn` e `--port`, confirmar prÃ©-visualizaÃ§Ã£o da linha de comando, tentar excluir perfil padrÃ£o (bloqueado) e confirmar persistÃªncia apÃ³s reiniciar.

### Tests for User Story 4 (TDD â€” Red First) âš ï¸

- [X] T037 [P] [US4] Write failing unit tests for profile CRUD validation (`Profile.name` uniqueness and length, `Profile.is_default` delete protection, `Profile.port` range, `Profile.context_size >= 128`, `Profile.threads >= 1`, `Profile.flash_attention`, `Profile.extra_args` reserved-flag rejection including `-ngl`, `-t`, `-fa`, `--metrics`, and `Profile.host` / `Profile.allow_network_exposure` per `data-model.md`) in `src-tauri/src/domain/profile.rs`

### Implementation for User Story 4

- [X] T038 [US4] Implement profile store CRUD (`create`, `duplicate`, `update`, `delete`) with active-instance edit/delete lock and atomic persistence in `src-tauri/src/app/instance_manager.rs` and `src-tauri/src/infra/storage.rs`
- [X] T039 [US4] Expose `create_profile`, `duplicate_profile`, `update_profile`, and `delete_profile` Tauri commands in `src-tauri/src/app/commands.rs`
- [X] T040 [US4] Build standalone `ProfilesViewComponent` and `ProfileEditorModalComponent` (profile sidebar list with `PadrÃ£o` badge, `Restaurar PadrÃ£o`, binary/model file pickers, `GPU` vs `Somente CPU` exclusive selector without numeric `-ngl`, `-c`/`Threads (-t)`/`Flash Attention`/`--host`/`--port`/`extra_args`, `0.0.0.0` security confirmation dialog, pre-flight checks, and live command preview) in `src/app/components/profiles-view.component.ts` and `src/app/components/profile-editor-modal.component.ts`

**Checkpoint**: GestÃ£o completa de perfis customizados validada e persistida.

---

## Phase 7: User Story 5 - Rodar vÃ¡rias instÃ¢ncias com proteÃ§Ã£o de VRAM (Priority: P2)

**Goal**: Permitir mÃºltiplas instÃ¢ncias simultÃ¢neas de perfis distintos, bloqueando: segunda instÃ¢ncia do mesmo perfil, configuraÃ§Ã£o idÃªntica diferindo sÃ³ na porta, porta ocupada, e qualquer perfil `GPU` cuja `VRAM livre real âˆ’ modelo < reserva (mÃ­n. 2 GB)` (mantendo `Somente CPU` liberado), exibindo barra da RTX 3060 (`VRAM usada/livre`, temperatura, driver), `Sys RAM` e mapa `PORT POOL`.

**Independent Test**: Com mock de RTX 3060 12 GB (~11 GB livres), bloquear modelo de 9,5 GB, permitir modelo de 8 GB, bloquear segundo perfil de configuraÃ§Ã£o idÃªntica em outra porta e permitir perfil `Somente CPU` em paralelo.

### Tests for User Story 5 (TDD â€” Red First) âš ï¸

- [X] T041 [P] [US5] Write failing unit tests for `evaluate_vram_guard` (`VramGuardResult.context_reserve_bytes >= 2 GiB` floor per `data-model.md`, RTX 3060 11 GB free + 9.5 GB blocked vs 8 GB allowed, NVML read error blocking `Gpu` while bypassing for `CpuOnly`) in `src-tauri/src/domain/vram.rs`
- [X] T042 [P] [US5] Write failing unit tests for canonical config equivalence key (`Profile` ignoring `id`, `name`, `port` per `data-model.md`) and multi-instance port/profile conflict checks in `src-tauri/src/domain/profile.rs` and `src-tauri/src/app/instance_manager.rs`

### Implementation for User Story 5

- [X] T043 [US5] Implement `evaluate_vram_guard` and canonical config equivalence check in `src-tauri/src/domain/vram.rs` and `src-tauri/src/domain/profile.rs`
- [X] T044 [US5] Enforce multi-instance activation pipeline (`1 por perfil` â†’ `config Ãºnica` â†’ `porta livre` â†’ `guarda VRAM se Gpu`) and rich `VRAM_INSUFFICIENT` / `DUPLICATE_ACTIVE_CONFIG` / `PORT_IN_USE` details (including active VRAM-consuming instances and OS/monitor footprint) in `src-tauri/src/app/instance_manager.rs`
- [X] T045 [US5] Build standalone `GpuStatusBarComponent` footer & VRAM block card (showing `NVIDIA GeForce RTX 3060 12GB`, driver/temp, `VRAM USADA`, `VRAM Livre Real`, `Reserva mÃ­n. 2.0 GB`, `Sys RAM`, `LOOPBACK LOCK 127.0.0.1`, `PORT POOL`, and blocked-activation card with `Somente CPU` / `Verificar VRAM` actions) in `src/app/components/gpu-status-bar.component.ts` and `src/app/components/instance-panel.component.ts`

**Checkpoint**: Multi-instÃ¢ncia, telemetria de hardware e guarda de VRAM operando juntos de forma determinÃ­stica.

---

## Phase 8: User Story 6 - Uso em segundo plano pela bandeja do sistema (Priority: P3)

**Goal**: Ãcone na bandeja com status e aÃ§Ãµes rÃ¡pidas, minimizar ao fechar com instÃ¢ncias ativas (configurÃ¡vel), encerramento obrigatÃ³rio sem Ã³rfÃ£os ao clicar em `Sair`, notificaÃ§Ãµes Windows com janela oculta, `Iniciar com o Windows` opt-in, recuperaÃ§Ã£o de instÃ¢ncias remanescentes apÃ³s crash (`runtime.json`), limpeza de logs antigos, abrir pasta no Explorer e backup `.zip` das configuraÃ§Ãµes.

**Independent Test**: Fechar janela com instÃ¢ncia ativa e confirmar ida Ã  bandeja; parar ou sair pela bandeja garantindo zero processos Ã³rfÃ£os; testar detecÃ§Ã£o pÃ³s-crash via `runtime.json` oferecendo `Encerrar` ou `Reassumir controle`; exportar e restaurar backup `.zip`.

### Tests for User Story 6 (TDD â€” Red First) âš ï¸

- [X] T046 [P] [US6] Write failing unit/integration tests for `runtime.json` orphan verification (`RuntimeInstanceRecord.process_creation_time` match + `/health` check in `data-model.md`), `AppSettings` update floor validation (`vram_context_reserve_bytes >= 2 GiB`), and `.zip` backup export/import validation in `src-tauri/src/infra/storage.rs` and `src-tauri/src/app/instance_manager.rs`

### Implementation for User Story 6

- [X] T047 [US6] Implement `runtime.json` tracking on spawn/stop and startup orphan detection + `resolve_orphan_instance` (`terminate` / `reattach`) in `src-tauri/src/app/instance_manager.rs`
- [X] T048 [US6] Implement `tray.rs` (`TrayIconBuilder`, dynamic status items, start/stop profile actions, `Abrir Janela`, `Sair` calling mandatory shutdown of all Job Objects) in `src-tauri/src/app/tray.rs` and `src-tauri/src/lib.rs`
- [X] T049 [US6] Implement window close interception (`AppSettings.minimize_to_tray_on_close`), Windows native notifications when window is hidden (`ContextLimitExceeded`, `restart_exhausted`), and commands `get_settings`, `update_settings`, `get_orphan_instances`, `resolve_orphan_instance`, `open_data_folder`, `clean_old_logs`, `export_backup_zip`, `import_backup_zip` in `src-tauri/src/app/commands.rs` and `src-tauri/src/lib.rs`
- [X] T050 [P] [US6] Build standalone `SettingsViewComponent` (`ConfiguraÃ§Ãµes`: `Minimizar para bandeja`, `Iniciar com o Windows` opt-in via `@tauri-apps/plugin-autostart`, notificaÃ§Ãµes crÃ­ticas, timeout de inicializaÃ§Ã£o, reserva de VRAM `>= 2 GB`, limite de log + arquivos rotacionados, `Limpar Logs Antigos`, `Abrir Pasta no Explorer`, `Fazer Backup (.zip)` / restaurar, e card `100% Local-First & Offline` + informaÃ§Ãµes reais da build) in `src/app/components/settings-view.component.ts`
- [X] T051 [P] [US6] Build standalone `CloseConfirmModalComponent` (active PIDs list, hide to tray vs terminate all instances) and `OrphanRecoveryModalComponent` (terminate vs reattach surviving processes on startup) in `src/app/components/close-confirm-modal.component.ts` and `src/app/components/orphan-recovery-modal.component.ts`

**Checkpoint**: Todas as histÃ³rias (`US1`â€“`US6`) e extras completos e integrados.

---

## Phase 9: End-to-End (E2E) Suite, Polish & Cross-Cutting Gates

**Purpose**: Cobertura E2E completa na janela WebView2 real no Windows, log estruturado do app e verificaÃ§Ã£o integral de todos os gates da constituiÃ§Ã£o.

- [X] T052 [P] Configure structured application lifecycle logging (`%APPDATA%\LlamaServerManager\app.log` via `tracing`) for start, stop, retry attempts, VRAM blocks, and shutdown in `src-tauri/src/infra/storage.rs` and `src-tauri/src/lib.rs`
- [X] T053 [P] Add Angular 22 Vitest unit tests (`ng test`) for shell filtering/search, split/unified view switching, and profile validation helpers in `src/app/tests/shell-and-profile.spec.ts`
- [X] T054 Implement desktop UI E2E test suite (`WebdriverIO` + `@wdio/tauri-service` driving the compiled Windows Tauri + Angular 22 app against `fake_llama_server`: onboarding/default profile activation, `/health` `200 OK` + `HH:MM:SS` clock, shell log streaming + `ContextLimitExceeded` alert + `-c` increase & restart, 5-attempt auto-restart failure, GPU vs `Somente CPU` profile creation, VRAM guard block, and clean Exit) in `e2e/specs/llama_manager.e2e.ts` and `package.json` (`test:e2e`)
- [X] T055 Run all Constitution & E2E Quality Gates (`cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `npx tsc --noEmit`, `npm run lint`, `npm run test -- --watch=false`, `npm run build`, `npm run tauri build -- --debug --no-bundle`, `npm run test:e2e`) and execute scenarios Aâ€“E in [quickstart.md](./quickstart.md) verifying zero orphan processes on Exit

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 (Setup)**: Sem dependÃªncias â€” iniciar primeiro.
- **Phase 2 (Foundational)**: Depende da Phase 1 â€” **BLOQUEIA** todas as histÃ³rias (`US1`â€“`US6`).
- **Phase 3 (US1 - P1)**: Depende da Phase 2.
- **Phase 4 (US2 - P1)** & **Phase 5 (US3 - P1)**: Dependem da US1 (`InstanceManager` e UI base); `US2` e `US3` podem ser trabalhadas em paralelo apÃ³s US1.
- **Phase 6 (US4 - P2)** & **Phase 7 (US5 - P2)**: Dependem da US1 (`US5` integra com ativaÃ§Ã£o de `US1`/`US3` e equivalÃªncia de perfis de `US4`).
- **Phase 8 (US6 - P3)**: Depende de `US1`â€“`US3`.
- **Phase 9 (E2E & Polish)**: Depende de todas as histÃ³rias (`US1`â€“`US6`) concluÃ­das.

### Parallel Opportunities

- **Phase 1**: `T003`, `T004`, `T005` rodam em paralelo apÃ³s `T001`/`T002`.
- **Phase 2**: `T009` (NVML/`sysinfo`), `T010` (Portas), `T011` (`/health`/`/metrics`/`/slots`), `T013` (`fake_llama_server`), `T014` (tipos TS/service) e `T015` (shell Angular `Fluent Telemetry`) rodam em paralelo apÃ³s `T007`.
- **US1**: Testes `T016`, `T017`, `T018` em paralelo antes da implementaÃ§Ã£o; `T023` em paralelo com `T020`/`T021`.
- **US2**: `T025`, `T026`, `T027` em paralelo; `T032` (`AlertBannerComponent`) em paralelo com `T031`.
- **US5**: `T041` (testes VRAM) e `T042` (testes equivalÃªncia) em paralelo.
- **US6**: `T050` (`SettingsViewComponent`) e `T051` (modais) em paralelo apÃ³s `T049`.
- **Phase 9**: `T052` e `T053` em paralelo antes da execuÃ§Ã£o final `T054` â†’ `T055`.

---

## Parallel Example: User Story 1

```text
# 1. Testes TDD em paralelo (devem falhar antes da implementaÃ§Ã£o):
T016 [US1] unit tests em src-tauri/src/domain/profile.rs
T017 [US1] integration test em src-tauri/tests/instance_lifecycle_it.rs
T018 [US1] Angular Vitest spec em src/app/tests/uptime-clock.service.spec.ts

# 2. ApÃ³s T019-T021, frontend Angular e backend Rust avanÃ§am juntos:
T022 [US1] comandos Tauri em src-tauri/src/app/commands.rs
T023 [US1] serviÃ§os Angular Signals em src/app/services/
```

---

## Implementation Strategy (Entrega Completa)

1. **Base & Infraestrutura**: `Phase 1` + `Phase 2` â†’ fundaÃ§Ã£o compilÃ¡vel e testÃ¡vel (`fake_llama_server` + shell Angular 22 `Fluent Telemetry`).
2. **Core P1 (`US1` â†’ `US2` â†’ `US3`)**: ativaÃ§Ã£o, `/health` + telemetria `/metrics`/`/slots`, tela "shell" (individual/split/unificada) + alerta de contexto e recuperaÃ§Ã£o automÃ¡tica 5x.
3. **Multi-InstÃ¢ncia & Perfis (`US4` â†’ `US5`)**: perfis customizados (`GPU` total vs `Somente CPU`, `-t`, `--flash-attn`), equivalÃªncia canÃ´nica e guarda de VRAM (`â‰¥ 2 GB` livres).
4. **Windows & E2E (`US6` â†’ `Phase 9`)**: bandeja, recuperaÃ§Ã£o pÃ³s-crash (`runtime.json`), backup `.zip`, suÃ­te E2E Desktop real (`WebdriverIO` + `@wdio/tauri-service`) e gates finais.
