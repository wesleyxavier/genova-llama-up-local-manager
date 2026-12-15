# AGENTS.md — llama-server-manager

App desktop Windows (Tauri 2 + Angular 22) que gerencia instâncias do `llama-server` (llama.cpp): perfis de ativação, guarda de VRAM, ciclo de vida de processos, terminal de logs, alertas e bandeja do sistema.

Visão geral, stack e scripts: [README.md](README.md). Regras de governança (autorização, workflow, Graphify): globais, em `~/.agents/rules/`.

## Fluxo de trabalho

- **Spec Kit** (`.specify/`). Não existe `openspec/`.
- **Versionamento e Docs (Frontend)**: seguir Versionamento Semântico (`MAJOR.MINOR.PATCH`) em `feature/`, `bugfix/`, `hotfix/` e `release`; manter `docs/<versão>/design/` e `docs/<versão>/prd/`.
- A [constitution](.specify/memory/constitution.md) (**v4.0.0**) prevalece sobre qualquer outra prática do projeto. Todo `plan.md` precisa de "Constitution Check".
- `specs/001-llama-server-manager/`: app base v1.0.0 (55/55 tasks concluídas).
- `specs/002-redesign-multi-perfis/`: v2.0.0 — redesign em tema claro único, multi-perfis (`Principal`/`Auxiliar`/`Embedding`), modo `Híbrido MoE`, estimativa VRAM não-bloqueante + guarda RAM, Logs virtualizados e API HTTP local em loopback. Referências em `docs/2.0.0/design/telas-redesign.html` e `docs/2.0.0/prd/redesign-multi-perfis.md`.
- `specs/003-release-v2.0.0/`: release local v2.0.0 (empacotamento `.msi`, validação e documentação); notas de release em `docs/2.0.0/RELEASE_NOTES.md`.

### Estado atual (2026-12-15)

- Versão atual: **2.0.2**. Branches de base: `develop` e `master`. Nenhuma worktree ativa.
- O rascunho antigo em tema escuro (`001-redesign-ui-estetica`, descartado na §11 do PRD) foi excluído.
- Storybook e Angular Material foram removidos do projeto. As menções em `specs/001` a `003` são históricas.

## Arquitetura

```text
Angular (webview)                                Rust (src-tauri/src)
components → InstancesStore → TauriClientService ──invoke──► app/commands.rs
                    ▲                                             │
                    └──────────── eventos Tauri ◄──── app/instance_manager.rs
                                                         domain/   infra/
```

### Backend

| Arquivo | Responsabilidade |
| --- | --- |
| `lib.rs` | Bootstrap, registro dos comandos, plugins, scan de órfãos, tratamento do fechamento da janela |
| `app/commands.rs` | Camada fina de `#[tauri::command]`; sincroniza a bandeja após mutações |
| `app/instance_manager.rs` | Núcleo: CRUD de perfis, start/stop, supervisor, reinício, órfãos |
| `app/events.rs` | `InstanceState`, payloads e trait `EventSink` |
| `app/local_api.rs` | Servidor HTTP loopback (`127.0.0.1`) opt-in para automação local |
| `app/tray.rs` | Menu e tooltip da bandeja |
| `domain/config.rs` | `AppSettings`, `ApiError`, limites, migração de schema |
| `domain/memory_estimator.rs` | Parser GGUF e estimativa de VRAM/RAM (não-bloqueante para VRAM, guarda para RAM) |
| `domain/profile.rs` | `Profile`, validação, flags reservadas, montagem da linha de comando |
| `domain/vram.rs` | Guarda de VRAM e trait `VramProvider` |
| `domain/log_classifier.rs` | Classifica linhas do processo e gera alertas |
| `infra/process_win.rs` | Spawn sem janela, Windows Job Object, verificação por PID + creation time |
| `infra/storage.rs` | Config, backup, runtime records, logs rotacionados, zip |
| `infra/health_probe.rs` | `/health`, `/metrics`, `/slots` em `127.0.0.1` |
| `infra/port_probe.rs`, `infra/nvml_vram.rs` | Porta livre; leitura de VRAM via NVML (GPU índice 0) |

`VramProvider`, `PortChecker`, `HealthProbe` e `EventSink` são traits injetadas no `InstanceManager`; os testes substituem as implementações. `with_backoff_base_ms` encurta o backoff nos testes.

### Frontend

- Componentes standalone com template inline e classes Tailwind, em `src/app/components/`.
- Navegação por signal (`InstancesStore.activeTab`) e `@switch`; não há rotas configuradas.
- `InstancesStore` concentra o estado em signals, escuta os eventos e atualiza a VRAM a cada 5 s.
- `TauriClientService` é o ponto de acesso às APIs do Tauri. Alguns componentes também o injetam diretamente.
- `types/ipc.ts` espelha manualmente os tipos serializados do Rust.
- `profile-editor-modal.component.ts` é o editor embutido na tela de perfis (`data-testid="profile-editor"`).
- Tokens atuais em `src/styles.css` (`@theme`); muitos templates ainda usam cores hexadecimais literais. O app tem tema claro único.
- Alertas aparecem no sino da barra superior (`notifications-menu.component.ts`), não em banners.
- Manter `inlineCritical: false` em `angular.json`: um `<style>` inline faz o Tauri injetar nonce no CSP, o que bloqueia o CSS de runtime (CDK) só no app empacotado. Validar mudanças de CSS/CSP no build de release, pois o `tauri dev` não reproduz.

### Contrato IPC

Eventos consumidos pelo frontend: `instance:state-changed`, `instance:shell-line`, `alert:triggered`, `vram:updated`, `telemetry:updated`, `recovery:orphans-found`, `app:confirm-close-requested`.

Ao alterar um comando, evento ou tipo, atualizar em conjunto:

1. Rust (`commands.rs`, ou o struct/enum serializado);
2. `generate_handler!` em `lib.rs` (comando novo);
3. `types/ipc.ts` e `TauriClientService`;
4. [contracts/tauri-ipc.md](specs/001-llama-server-manager/contracts/tauri-ipc.md).

Campos de structs usam `snake_case` no JSON. Argumentos de `invoke` usam `camelCase` (`profileId`).

## Invariantes (não quebrar)

**Execução e segurança**

- Spawn direto do executável com lista de argumentos. Sem shell e sem scripts `.ps1`/`.bat` em runtime.
- O webview não recebe permissão de shell nem de filesystem em `capabilities/default.json`.
- Rede somente local para as instâncias gerenciadas. Sem telemetria; fontes, ícones e assets ficam no bundle (CSP em `tauri.conf.json`).
- Host fora de loopback exige `allow_network_exposure`.

**Perfis**

- O perfil `default` não pode ser excluído.
- Perfil com instância ocupada não pode ser editado nem excluído.
- Flags em `RESERVED_FLAGS` não são aceitas em `extra_args`. Flag nova controlada por campo dedicado precisa entrar nessa lista.
- Modo GPU usa `-ngl 999`; Somente CPU usa `-ngl 0`. Não há offload parcial.

**Processos**

- Status `active` somente após `/health` responder 200 com `status: "ok"`.
- Guardas antes de todo spawn, inclusive no reinício: arquivos, configuração ativa duplicada, porta e VRAM.
- Guarda de VRAM: `livre − tamanho do modelo ≥ reserva` (mínimo 2 GiB). Falha de leitura bloqueia o modo GPU.
- Máximo de 5 reinícios consecutivos, com backoff de 2/4/8/16/32 s. Ativação saudável zera o contador. Parada manual não reinicia.
- O Job Object é criado **sem** `KILL_ON_JOB_CLOSE`, de propósito: após crash do app, os processos sobrevivem para serem reassumidos ou encerrados.
- Processo órfão é identificado por PID **e** creation time.
- Não manter o lock de `ManagerInner` durante chamada que o readquire (`record_system_line`, `emit_current_vram`).

**Persistência** (`%APPDATA%\LlamaServerManager\`: `config.json`, `config.json.bak`, `runtime.json`, `app.log`, `logs/`)

- Escrita de config e runtime via `atomic_write_bytes`.
- Mudança no formato persistido exige ajuste em `migrate_config_json`, incremento de `CURRENT_SCHEMA_VERSION` e teste de migração.

## Convenções

- Textos de UI, mensagens de erro, logs e documentação em PT-BR; identificadores em inglês.
- Erros expostos ao frontend usam `ApiError` com `ApiErrorCode`.
- TypeScript `strict`; signals e `inject()`. Prettier: 100 colunas, aspas simples.
- Rust: `rustfmt.toml` com 100 colunas.
- Preservar os atributos `data-testid`, usados pelos testes E2E.
- TDD é obrigatório no backend Rust (Princípio III).

## Verificação

| Comando | Escopo |
| --- | --- |
| `npm run typecheck` | Tipos do app (não inclui specs) |
| `npm run lint` | `src/` e `e2e/` |
| `npm run test` | Vitest, em `src/app/tests/` |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Testes unitários e `tests/instance_lifecycle_it.rs` |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | Formatação |
| `cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings` | Lint Rust |
| `npm run test:e2e` | Build debug + WebdriverIO, com `APPDATA` isolado |

Os testes de ciclo de vida usam o binário `fake_llama_server` (`src-tauri/tests/bin/`), com o modo definido por `--fake-mode` ou `FAKE_LLAMA_MODE`.

## Pendências conhecidas

Identificadas por análise estática, sem reprodução em execução. Não corrigir sem uma tarefa aprovada.

1. **Job Object:** se `AssignProcessToJobObject` falhar, há apenas um warning. `stop_instance` e `shutdown_all` continuam usando o job, sem fallback por PID, e o processo pode sobreviver.
2. **Falha no spawn:** se `CreateJobObjectW` falhar depois de o processo iniciar, a função retorna erro sem encerrá-lo.
3. **Órfãos:** `Terminate` e instâncias reassumidas não têm job; `terminate_pid_force` encerra só o PID, não a árvore (a constitution exige a árvore).
4. **Constitution x v2.0.0:** tema claro único, CDK e persistência de estado da janela (`tauri-plugin-window-state`) implementados na v2.0.0 (conforme Constitution v4.0.0).
5. **Acessibilidade:** quase não há atributos `aria-*` nos arquivos de componentes (Princípio VIII).

## Graphify

Em 2026-11-30, `graphify-out/` continha apenas `cache/`, sem `graph.json`: `graphify query` falha. Gerar o grafo (`graphify update .`) antes de usá-lo.
