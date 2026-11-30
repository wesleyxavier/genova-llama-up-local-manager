# AGENTS.md — llama-server-manager

App desktop Windows (Tauri 2 + Angular 22) que gerencia instâncias do `llama-server` (llama.cpp): perfis de ativação, guarda de VRAM, ciclo de vida de processos, terminal de logs, alertas e bandeja do sistema.

Visão geral, stack e scripts: [README.md](README.md). Regras de governança (autorização, workflow, Graphify): globais, em `~/.agents/rules/`.

## Fluxo de trabalho

- **Spec Kit** (`.specify/`). Não existe `openspec/`.
- A [constitution](.specify/memory/constitution.md) (v2.2.0) prevalece sobre qualquer outra prática do projeto. Todo `plan.md` precisa de "Constitution Check".
- `specs/001-llama-server-manager/`: app base (55/55 tasks marcadas).
- `specs/001-redesign-ui-estetica/`: redesign visual. As duas pastas usam o prefixo `001`.

### Estado do redesign (verificado em 2026-11-30)

- O trabalho está em `worktrees/feature/001-redesign-ui-estetica`, com **alterações sem commit** (código, `.storybook/`, fontes, `ThemeService`, stories). Não remover nem recriar essa worktree.
- O `tasks.md` do redesign está com 0/55 marcadas, tanto em `master` quanto na worktree. Não usar os checkboxes para medir o progresso.
- `master` não contém o redesign. Antes de mexer em UI, confirmar com o usuário em qual árvore trabalhar.
- Branches locais: `master` e `feature/001-redesign-ui-estetica`. Não há `main`, `develop` nem remote. Confirmar a branch base antes de criar worktree ou PR.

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
| `app/tray.rs` | Menu e tooltip da bandeja |
| `domain/config.rs` | `AppSettings`, `ApiError`, limites, migração de schema |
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
- Tokens atuais em `src/styles.css` (`@theme`); muitos templates ainda usam cores hexadecimais literais. Em `master` existe apenas o tema escuro.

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

## Pendências conhecidas (leitura de código em 2026-11-30, `master`)

Identificadas por análise estática, sem reprodução em execução. Não corrigir sem uma tarefa aprovada.

1. **Bandeja desatualizada:** `refresh_tray()` emite `tray:sync-requested`, mas não há listener no Rust nem no frontend. Transições feitas pelo supervisor (ativação saudável, reinício, falha permanente) não atualizam o menu até outra ação chamar `sync_tray_menu`.
2. **Job Object:** se `AssignProcessToJobObject` falhar, há apenas um warning. `stop_instance` e `shutdown_all` continuam usando o job, sem fallback por PID, e o processo pode sobreviver.
3. **Falha no spawn:** se `CreateJobObjectW` falhar depois de o processo iniciar, a função retorna erro sem encerrá-lo.
4. **Órfãos:** `Terminate` e instâncias reassumidas não têm job; `terminate_pid_force` encerra só o PID, não a árvore (a constitution exige a árvore).
5. **`vram_blocked`:** o `AlertKind` existe em Rust e TypeScript, mas nenhum ponto do backend o emite.
6. **Constitution x `master`:** Angular Material, CDK, Storybook, temas claro/escuro e persistência da janela são exigidos, mas estão ausentes em `master` (são o escopo do redesign).
7. **Acessibilidade:** quase não há atributos `aria-*` nos arquivos de componentes (Princípio VIII).
8. **README:** a árvore de pastas indica `src/PROJETOS/DESIGN/`, diferente do caminho atual.

## Graphify

Em 2026-11-30, `graphify-out/` continha apenas `cache/`, sem `graph.json`: `graphify query` falha. Gerar o grafo (`graphify update .`) antes de usá-lo.
