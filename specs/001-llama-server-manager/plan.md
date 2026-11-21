# Implementation Plan: Llama Server Manager

**Branch**: `001-llama-server-manager` | **Date**: 2026-11-18 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/001-llama-server-manager/spec.md`

## Summary

Aplicativo desktop Windows (Tauri 2.x + Rust + Angular 22/TypeScript) para gerenciar múltiplas
instâncias simultâneas do `llama-server.exe` de forma 100% local e offline. O sistema oferece um
perfil padrão e perfis customizados com ativação estritamente interna (sem scripts externos),
dois modos exclusivos de processamento (`GPU` total via `-ngl 999` ou `Somente CPU` via `-ngl 0`),
guarda de VRAM em tempo real via NVML exigindo ao menos `2 GiB` livres para contexto após o
modelo, exclusividade de porta e configuração, verificação de saúde em `/health`, reinício
automático em até 5 tentativas, tela "shell" somente leitura por servidor com detecção prioritária
de estouro de limite de contexto, relógio `HH:MM:SS` sem deriva, bandeja do sistema e autostart
opt-in no Windows.

## Technical Context

**Language/Version**: Rust `1.100.0` (stable, `edition = "2021"`/`"2024"`) no backend; Angular `22`
(standalone components + Signals + zoneless) com TypeScript `6.0+` (`strict: true`) no frontend
(requer `Node ^22.22.0 || ^24.15.0 || >= 26.0.0`; ambiente atual em `v22.20.0` precisa de update
para `>= 22.22.0`).  
**Primary Dependencies**:
- Backend Rust (`src-tauri`): `tauri = "2"` (feature `tray-icon`), `tauri-plugin-dialog`,
  `tauri-plugin-notification`, `tauri-plugin-autostart`, `tokio` (async process/IO/timers),
  `serde` / `serde_json`, `reqwest` (sem proxy, loopback `/health`/`/metrics`/`/slots` apenas),
  `nvml-wrapper` (leitura de VRAM, temperatura e driver NVIDIA via `nvml.dll`), `sysinfo` (RAM do
  sistema e núcleos CPU locais), `zip` (exportação/restauração de backup `.zip`), `windows-sys`
  (Win32 Job Objects, `CREATE_NO_WINDOW`, `GetProcessTimes`), `chrono`, `uuid`, `tracing`.
- Frontend (`src`): `@angular/core` `22.x`, `@angular/common`, `@angular/forms`, `@tauri-apps/api`,
  `@tauri-apps/plugin-dialog`, `@tauri-apps/plugin-notification`, `@tauri-apps/plugin-autostart`,
  `lucide-angular` (ícones), design system `Fluent Telemetry` (`Inter` + `JetBrains Mono`, tema
  escuro Windows 11 Mica/Acrylic).  
**Storage**: Arquivos JSON e logs locais em `%APPDATA%\LlamaServerManager\` (`config.json`
versionado com backup `.bak` pré-migração, `runtime.json`, `app.log`, `logs/<profile_id>.log`
rotacionado por tamanho e quantidade configuráveis, além de pacotes `.zip` sob demanda).  
**Testing**: `cargo test` (TDD unitário no domínio + E2E backend com binário `fake_llama_server`),
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `tsc --noEmit`, `ng lint` /
`eslint`, `ng test` (Vitest + `jsdom`, runner padrão do Angular 22) e **E2E Desktop real no
Windows** (`WebdriverIO` + `@wdio/tauri-service` dirigindo o app compilado no WebView2 contra
`fake_llama_server`).  
**Target Platform**: Windows 10 e Windows 11 (x64); GPU dedicada única de referência: NVIDIA
RTX 3060 12 GB.  
**Project Type**: Desktop app (Tauri 2.x: backend Rust + frontend Angular 22).  
**Performance Goals**:
- Linhas `stdout`/`stderr` exibidas na tela "shell" em `<= 1 s` (streaming via eventos Tauri).
- Alerta de estouro de limite de contexto exibido em `<= 2 s`.
- Relógio de tempo ativo `HH:MM:SS` com divergência `<= 1 s` após 1 hora (cálculo por diferença
  contra `activated_at_epoch_ms`).
- Suporte fluido a `>= 3` instâncias simultâneas (ou quantas couberem na VRAM mantendo `>= 2 GiB`).  
**Constraints**:
  - 100% offline/local-first; zero telemetria; única comunicação de rede permitida é HTTP
  loopback (`127.0.0.1:<port>`) às próprias instâncias gerenciadas (`/health`, `/metrics`,
  `/slots`, sem proxy).
- Nenhuma execução de scripts externos; zero concatenação de comando em shell.
- Capabilities Tauri mínimas (sem `fs` e sem `shell` expostos ao webview).
- `vram_context_reserve_bytes >= 2 GiB` inegociável para perfis `GPU`.  
**Scale/Scope**: Single-user desktop utility, ~1–5 perfis típicos, 1 janela principal + bandeja
do sistema + modais de perfil/configurações/recuperação.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

### Pré-Design Gate (Constitution v2.1.0)

| Princípio | Verificação | Status |
|---|---|---|
| I. Perfis de Ativação | Perfil padrão (`llama-server.exe`, `.gguf`, args padrão) + customizados; ativação 100% interna sem scripts; modos exclusivos `GPU` (`-ngl 999`) e `Somente CPU` (`-ngl 0`); pré-visualização antes de ativar. | PASS |
| II. Processos, VRAM e Multi-instância | Max 1 instância/perfil; bloqueio de config duplicada; porta exclusiva; guarda VRAM (`free - model >= 2 GiB`); `/health` confirma `ativo`; Job Object sem órfãos no Stop/Sair; auto-restart até 5x. | PASS |
| III. Test-First no Backend Rust | Domínio desacoplado via traits (`VramProvider`, `PortChecker`, `HealthProbe`) + testes de integração com `fake-llama-server`. | PASS |
| IV. Observabilidade ("Shell", Erros, Relógio) | Tela "shell" somente leitura por instância via eventos; classificador priorizando `ContextLimitExceeded`; `activated_at` + `HH:MM:SS`; logs rotacionados e log estruturado do app. | PASS |
| V. Local-First e Privacidade | Offline total, `no_proxy` em loopback `/health`, host padrão `127.0.0.1` com aviso explícito para exposição, dados só em `%APPDATA%`. | PASS |
| VI. Integração Nativa Windows | Bandeja (`tray-icon`), minimizar ao fechar (configurável), encerrar tudo ao Sair, notificações com janela oculta, recuperação pós-crash (`runtime.json`), autostart opt-in (desligado por padrão). | PASS |
| VII. Execução Segura e Simplicidade | Lista de argumentos direta sem shell, proibição de scripts externos, capabilities Tauri mínimas (sem `fs`/`shell` no frontend), arquitetura enxuta (YAGNI). | PASS |

### Pós-Design Gate (após Phase 0 & Phase 1)

- **Decision Check (`research.md`)**: Job Objects configurados **sem** `KILL_ON_JOB_CLOSE` permitem que `TerminateJobObject` elimine toda a árvore no **Parar**/**Sair** e, simultaneamente, preservam processos após encerramento abrupto do app para detecção/reassunção via `runtime.json` (FR-031). Nenhuma violação ao Princípio II ou VI.
- **Data Model & Contracts Check (`data-model.md`, `contracts/tauri-ipc.md`)**: Todos os comandos passam pelo backend Rust; `extra_args` rejeita flags reservadas (`-m`, `-c`, `--host`, `--port`, `-ngl`) impedindo bypass de porta, host ou modo GPU/CPU; cálculo de equivalência canônica cobre FR-010; esquema de configuração inclui `schema_version` e backup `.bak`.
- **Resultado**: **PASS** sem violações (nenhuma entrada necessária em Complexity Tracking).

## Project Structure

### Documentation (this feature)

```text
specs/001-llama-server-manager/
├── plan.md              # Este arquivo (/speckit-plan)
├── research.md          # Phase 0: decisões técnicas e alternativas
├── data-model.md        # Phase 1: entidades, máquina de estados, persistência
├── quickstart.md        # Phase 1: gates automatizados e cenários E2E
├── contracts/
│   └── tauri-ipc.md     # Phase 1: comandos invoke, eventos e contrato llama-server
└── tasks.md             # Phase 2 (/speckit-tasks - não criado pelo /speckit-plan)
```

### Source Code (repository root)

```text
package.json
angular.json
tsconfig.json
tsconfig.app.json
tsconfig.spec.json
src/
├── main.ts
├── index.html
├── styles.css
└── app/
    ├── app.config.ts                     # Configuração zoneless/Signals do Angular 22
    ├── app.component.ts                  # Shell principal Fluent Telemetry + título customizado
    ├── types/
    │   └── ipc.ts                        # Tipos TypeScript espelhando contracts/tauri-ipc.md
    ├── services/
    │   ├── tauri-client.service.ts       # Serviço injectable sobre invoke() e listen()
    │   ├── instances.store.ts            # Store com Angular Signals sincronizado por eventos
    │   └── uptime-clock.service.ts       # Relógio HH:MM:SS baseado em activated_at_epoch_ms
    ├── components/
    │   ├── nav-sidebar.component.ts      # Navegação lateral + status offline/VRAM
    │   ├── instance-panel.component.ts   # Cards de instância, controles, data/hora, relógio, t/s
    │   ├── gpu-status-bar.component.ts   # Barra RTX 3060, Sys RAM, PORT POOL e bloqueio VRAM
    │   ├── alert-banner.component.ts     # Alertas destacados (estouro de contexto, 5 falhas)
    │   ├── shell-view.component.ts       # Tela "shell" (abas, Modo Split, Visão Unificada)
    │   ├── profiles-view.component.ts    # Lista de perfis, restauração e pré-visualização
    │   ├── profile-editor-modal.component.ts # Edição (GPU vs Somente CPU, -t, --flash-attn)
    │   ├── settings-view.component.ts    # Autostart opt-in, bandeja, logs, Explorer, .zip
    │   ├── close-confirm-modal.component.ts  # Confirmação ao fechar com instâncias ativas
    │   └── orphan-recovery-modal.component.ts # Encerrar/Reassumir após crash do app
    └── tests/
        ├── uptime-clock.service.spec.ts  # Teste Vitest de precisão do relógio
        └── shell-and-profile.spec.ts     # Testes Vitest de filtros shell e validação de perfil

e2e/
├── wdio.conf.ts                # Configuração WebdriverIO + @wdio/tauri-service (WebView2)
└── specs/
    └── llama_manager.e2e.ts    # Fluxos E2E ponta a ponta na janela real contra fake_llama_server

src-tauri/
├── Cargo.toml
├── build.rs
├── tauri.conf.json
├── capabilities/
│   └── default.json            # Permissões mínimas: core, dialog, notification, autostart
├── src/
│   ├── main.rs
│   ├── lib.rs                  # Bootstrap Tauri, plugins, setup da bandeja e shutdown hook
│   ├── domain/                 # Núcleo puro (TDD obrigatório, sem dependência Tauri)
│   │   ├── mod.rs
│   │   ├── profile.rs          # Validação, args builder, chave de equivalência, default
│   │   ├── vram.rs             # Trait VramProvider + guarda de VRAM (reserva >= 2 GiB)
│   │   ├── log_classifier.rs   # Classificação (ContextLimitExceeded prioritário)
│   │   └── config.rs           # AppSettings, schema_version e migração
│   ├── infra/                  # Adaptadores Windows / IO
│   │   ├── mod.rs
│   │   ├── nvml_vram.rs        # NvmlVramProvider (nvml.dll)
│   │   ├── port_probe.rs       # Trait PortChecker + TcpPortChecker
│   │   ├── health_probe.rs     # Trait HealthProbe + loopback HTTP /health (no_proxy)
│   │   ├── process_win.rs      # Job Object, CREATE_NO_WINDOW, GetProcessTimes
│   │   └── storage.rs          # JSON atômico, .bak pré-migração, log rotacionado
│   └── app/                    # Orquestração Tauri + máquina de estados
│       ├── mod.rs
│       ├── instance_manager.rs # Ciclo de vida, 5 tentativas, streaming shell, órfãos
│       ├── commands.rs         # #[tauri::command] handlers
│       ├── events.rs           # Emissão de eventos tipados
│       └── tray.rs             # TrayIconBuilder e menu dinâmico
└── tests/
    ├── bin/
    │   └── fake_llama_server.rs # Binário simulado para testes de integração
    └── instance_lifecycle_it.rs # Testes E2E backend (saúde, shell, contexto, 5x retry, kill)
```

**Structure Decision**: Aplicação Tauri 2.x padrão em repositório único (`src/` para frontend
Angular 22 + TypeScript com `dist/llama-server-manager/browser` e `src-tauri/` para backend Rust).
O backend separa explicitamente `domain/` (regras puras testadas via TDD com mocks), `infra/`
(Win32 Job Objects, NVML, `sysinfo`, loopback HTTP, disco/zip) e `app/` (orquestração de
instâncias e ponte Tauri), atendendo aos Princípios III e VII da constituição.

## Complexity Tracking

| Deviation / Clarification | Why Needed | Simpler Alternative Rejected Because |
|---|---|---|
| E2E Desktop adicional via `WebdriverIO` + `@wdio/tauri-service` | Testar de ponta a ponta a UI Angular 22 real no WebView2 junto ao backend Rust e processos Windows | Apenas testes unitários Vitest (`ng test`) + Rust não exercitam a integração WebView2 ↔ IPC ↔ DOM |
