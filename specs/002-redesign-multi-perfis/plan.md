# Implementation Plan: Redesign Visual (Tema Claro) e Multi-Perfis v2.0.0

**Branch**: `feature/2.0.0-redesign-multi-perfis` | **Date**: 2026-12-11 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/002-redesign-multi-perfis/spec.md`, PRD `docs/2.0.0/prd/redesign-multi-perfis.md` e design `docs/2.0.0/design/telas-redesign.html`.

## Summary

Evoluir o Llama Server Manager para a versão **2.0.0** em duas frentes coordenadas:
1. **Backend Rust (TDD)**: modelo de perfis multi-função (`principal`, `auxiliary`, `embedding`) com portas padrão `11435`/`11436`/`11437`, modo `hybrid` MoE, campos dedicados completos (draft/MTP, mmproj, KV cache K/V, batch, warmup, alias, seed, embedding/pooling), executável global com sobrescrita por perfil, migração de schema `v1 → v2`, estimador calibrado de VRAM (aviso não-bloqueante com reserva 2 GB + tolerância 500 MB) e guarda de RAM, detecção Win32 de processo externo dono de porta, troca exclusiva de Principal, auto-subida/auto-reassunção de perfis `start_with_app`, correção do classificador `W`/`E`, sincronização automática da bandeja (VRAM + RAM separadas) e API HTTP local opt-in em loopback (`127.0.0.1:11440`).
2. **Frontend Angular 22 + Angular Material/CDK + Storybook**: redesign completo em **tema claro único** fiel a `docs/2.0.0/design/telas-redesign.html` (`#F6F5FB`, `#FFFFFF`, `#4B3FC4`, `#0B7A52`, `Plus Jakarta Sans` + `JetBrains Mono` offline), menu superior integrado à barra de título própria (responsivo < 720 px), persistência de janela (`tauri-plugin-window-state`), barra VRAM+RAM segmentada por instância, linhas compactas expansíveis na tela Instâncias, editor de Perfis com seletor e estimativa ao vivo, tela Logs em lotes por quadro + `CdkVirtualScrollViewport` + pausa ao rolar, Configurações explícitas com API local e acessibilidade WCAG 2.1 AA.

## Technical Context

**Language/Version**: Rust (stable, edition 2021) + TypeScript 5.x (`strict: true`) / Angular 22 (standalone + Signals)
**Primary Dependencies**: Tauri 2.x, `tauri-plugin-window-state`, `nvml-wrapper`, `sysinfo`, `windows` (Win32 Job Object + `GetExtendedTcpTable`), `axum` (API local loopback sobre `tokio`), `@angular/material`, `@angular/cdk`, Tailwind CSS v4, Storybook 10
**Storage**: JSON local em `%APPDATA%\LlamaServerManager` (`config.json` v2 com `atomic_write_bytes` + `config.json.bak`, `runtime.json`, `logs/*.log` rotacionados)
**Testing**: `cargo test` (TDD unit + `instance_lifecycle_it.rs` com `fake_llama_server`), Vitest (`npm run test` + `npm run test:stories`), WebdriverIO E2E (`npm run test:e2e`)
**Target Platform**: Windows 10 / 11 x64 (desktop, GPU dedicada única NVML índice 0)
**Project Type**: Desktop App (Tauri 2 + Angular 22)
**Performance Goals**: Renderização de Logs fluida a ≥ 500 linhas/s em lotes por quadro (`requestAnimationFrame`) com lista virtualizada; estimativa de memória < 20 ms; erro de estimativa VRAM ≤ 1 GB
**Constraints**: 100% offline (fontes/ícones locais, zero CDN/telemetria), zero scripts `.ps1`/`.bat` em runtime, spawn direto por vetor de argumentos, capabilities Tauri mínimas, API local estritamente `127.0.0.1`
**Scale/Scope**: 1 desenvolvedor, dezenas de perfis, 1–5 instâncias simultâneas em portas distintas

## Constitution Check (v4.0.0)

*GATE: Verificado antes do design (Pré-Design) e reconfirmado após Phase 1 (Pós-Design).*

| Princípio (Constitution v4.0.0) | Pré-Design | Pós-Design | Evidência / Conformidade |
| --- | --- | --- | --- |
| **I. Perfis Multi-função, Padrão e Customizável** | PASS | PASS | `ProfileRole` (`11435`/`11436`/`11437`), `ProcessingMode` (`gpu`/`cpu_only`/`hybrid`), executável global + sobrescrita, `RESERVED_FLAGS` completo, omissão de campos opcionais vazios (`data-model.md`). |
| **II. Processos, Memória (VRAM/RAM) e Multi-instância** | PASS | PASS | VRAM não-bloqueante com reserva 2 GB − tolerância 500 MB e aviso em falha NVML; guarda de RAM; dono externo da porta via Win32; troca de Principal com modal na UI e direta na API; auto-subida/auto-reassunção de `start_with_app`; limite de 5 reinícios preservado. |
| **III. Test-First no Backend Rust (NON-NEGOTIABLE)** | PASS | PASS | Todas as tarefas de backend em `tasks.md` exigem testes unitários/integração escritos antes da implementação; `VramProvider`, `RamProvider` e `PortOwnerProbe` atrás de traits. |
| **IV. Observabilidade (Logs, Erros, Tempo Ativo)** | PASS | PASS | Lotes por quadro + buffer circular + `CdkVirtualScrollViewport` + pausa ao rolar; `W` → `warn`, `E` → `error`; aumento de contexto validado antes de derrubar instância. |
| **V. Local-First, Privacidade e API Local Loopback** | PASS | PASS | Fontes `Plus Jakarta Sans`, `JetBrains Mono` e ícones locais em `public/fonts/`; API local opt-in estritamente `127.0.0.1` (`contracts/local-api.md`); zero telemetria. |
| **VI. Integração Nativa com Windows** | PASS | PASS | Bandeja sincronizada automaticamente no backend Rust (elimina pendência #1), VRAM e RAM em linhas separadas, lista plana, notificações com janela oculta. |
| **VII. Execução Segura e Simplicidade** | PASS | PASS | Spawn direto sem shell; `GetExtendedTcpTable` nativo sem `netstat`; capabilities mínimas inalteradas. |
| **VIII. Design System, Tema Claro Único e UX** | PASS | PASS | Tokens `--lsm-*` fiéis a `telas-redesign.html`, Angular Material + CDK, Storybook no tema claro, menu superior na barra de título (< 720 px responsivo), `tauri-plugin-window-state`, WCAG 2.1 AA. |
| **IX. Especulação, Multimodal e Parâmetros Avançados** | PASS | PASS | Validação condicional de `--model-draft` e `--mmproj`, omissão limpa de flags opcionais, `--embedding` sem pooling padrão oculto. |

**Resultado**: ZERO violações não justificadas.

## Project Structure

### Documentation (this feature)

```text
docs/2.0.0/
├── design/telas-redesign.html           # Mockup HTML aprovado (6 telas)
└── prd/redesign-multi-perfis.md         # PRD consolidado

specs/002-redesign-multi-perfis/
├── spec.md                              # Especificação funcional e user stories
├── plan.md                              # Este arquivo
├── research.md                          # Decisões técnicas e investigação
├── data-model.md                        # Entidades, restrições, migração v1→v2
├── quickstart.md                        # Guia de verificação E2E e gates
├── checklists/requirements.md           # Checklist de qualidade da spec
├── contracts/
│   ├── tauri-ipc.md                     # Comandos, eventos e ApiErrorCode
│   ├── local-api.md                     # API HTTP loopback 127.0.0.1
│   ├── design-tokens.md                 # Tokens CSS tema claro único
│   └── ui-components.md                 # Primitivas, telas, a11y e data-testid
└── tasks.md                             # Checklist executável por fases
```

### Source Code (repository root — `worktrees/feature/2.0.0-redesign-multi-perfis`)

```text
src-tauri/src/
├── lib.rs                               # Bootstrap, window-state plugin, handlers, local API start, auto-start
├── app/
│   ├── commands.rs                      # Comandos Tauri (novos + estendidos)
│   ├── events.rs                        # Payloads estendidos + sincronização automática da bandeja
│   ├── instance_manager.rs              # Troca Principal, auto-subida/reassunção, aumento de contexto, estimativa
│   ├── local_api.rs                     # [NOVO] Servidor HTTP axum estritamente em 127.0.0.1
│   └── tray.rs                          # Menu/tooltip com VRAM e RAM separados, lista plana
├── domain/
│   ├── config.rs                        # AppSettings v2, ApiErrorCode novos, migrate_config_json v1→v2
│   ├── profile.rs                       # Profile v2, ProfileRole, ProcessingMode::Hybrid, RESERVED_FLAGS v2
│   ├── memory_estimator.rs              # [NOVO] Parser leve de cabeçalho GGUF + fórmula VRAM/RAM + aviso/déficit
│   ├── vram.rs                          # VramSnapshot + InstanceMemoryUsage + HostSystemStats com ram_free
│   └── log_classifier.rs                # Classificação W→warn / E→error + amostras reais
└── infra/
    ├── nvml_vram.rs                     # Leitura VRAM global + por PID + RAM livre/por PID
    ├── port_probe.rs                    # Trait PortOwnerProbe + Win32 GetExtendedTcpTable
    ├── process_win.rs                   # Preservado
    ├── health_probe.rs                  # Preservado
    └── storage.rs                       # Preservado (atomic_write_bytes + backup)

src/
├── styles.css                           # Tokens --lsm-* (tema claro único) + @font-face locais + overrides Material
├── public/fonts/                        # Plus Jakarta Sans, JetBrains Mono e Material Icons (.woff2 offline)
└── app/
    ├── types/ipc.ts                     # Espelho completo dos tipos Rust v2
    ├── services/
    │   ├── tauri-client.service.ts      # Novos invokes tipados
    │   └── instances.store.ts           # Fila + flush rAF para logs, estimativa, troca Principal, ordenação
    ├── ui/                              # [NOVO] Primitivas reutilizáveis + *.stories.ts
    │   ├── action-button.component.ts
    │   ├── status-pill.component.ts
    │   ├── metric-bar.component.ts
    │   ├── empty-state.component.ts
    │   └── icon.component.ts
    └── components/
        ├── top-nav-bar.component.ts     # [NOVO] Substitui nav-sidebar (barra de título + 4 abas + chip VRAM)
        ├── gpu-status-bar.component.ts  # Barras segmentadas VRAM + RAM + portas ativas
        ├── instance-panel.component.ts  # Lista de linhas ordenadas, detalhe expansível, faixas inline, menu
        ├── profiles-view.component.ts   # Seletor superior + editor em seções + painel estimativa/preview
        ├── shell-view.component.ts      # CdkVirtualScrollViewport + pausa ao rolar + filtros 1 linha
        ├── settings-view.component.ts   # Executável global, tolerância VRAM, API local, backup
        ├── alert-banner.component.ts    # Banners de alerta (contexto, vram_blocked, erro)
        ├── switch-principal-modal.component.ts # [NOVO] Modal de troca de Principal na UI
        ├── close-confirm-modal.component.ts    # Visual tema claro
        └── orphan-recovery-modal.component.ts  # Visual tema claro + nota auto-reassunção
```

## Complexity Tracking

| Item | Why Needed | Simpler Alternative Rejected Because |
| --- | --- | --- |
| Parser mínimo de cabeçalho GGUF (`memory_estimator.rs`) | Calcular KV cache e fração MoE dentro da meta SC-003 (erro ≤ 1 GB) sem spawnar `llama-server` | Estimativa só pelo tamanho do `.gguf` erra em > 10 GB no Qwen 35B MoE e ignora contexto 128k |
| Servidor HTTP local `axum` (`app/local_api.rs`) | Atender US5 (Cline/Roo/OpenCode/scripts consultando e trocando modelos em `127.0.0.1`) | IPC Tauri não é acessível a processos externos locais sem CLI/HTTP |
| `CdkVirtualScrollViewport` + fila `requestAnimationFrame` | Resolver congelamento de Logs sob rajadas ≥ 500 linhas/s (SC-004) | `@for` direto no DOM trava o WebView2 com milhares de nós |
