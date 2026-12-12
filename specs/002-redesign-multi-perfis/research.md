# Research & Technical Decisions: Redesign Visual e Multi-Perfis v2.0.0

**Branch**: `feature/2.0.0-redesign-multi-perfis` | **Date**: 2026-12-11

## 1. Fórmula de Estimativa de VRAM e RAM (Modo GPU, CPU e Híbrido MoE)

- **Decision**: Implementar um estimador puro em `src-tauri/src/domain/memory_estimator.rs` que lê tamanhos reais dos arquivos `.gguf` (modelo principal, draft e mmproj) e metadados leves do cabeçalho GGUF (quando legíveis: `n_layer`, `n_head_kv`, `head_dim` ou `n_embd`/`n_head`, `expert_count`) com fallback conservador caso algum metadado falhe.
  - **KV Cache**: `2 * n_layer * n_head_kv * head_dim * context_size * slots * bytes_per_elem(k, v)` (onde `f16`/`bf16` = 2 B, `q8_0` = 1.0625 B, `q4_0` = 0.5625 B; se `parallel` vazio, assume 1 slot para estimativa; se metadado ausente, fallback proporcional ao tamanho do modelo + contexto).
  - **Modo GPU**: `vram = model_bytes + draft_bytes + (mmproj_bytes se !mmproj_cpu) + kv_cache_bytes + overhead_margin (~350 MiB)`. `ram = mmproj_bytes se mmproj_cpu else 0`.
  - **Modo Somente CPU**: `vram = 0`. `ram = model_bytes + draft_bytes + mmproj_bytes + kv_cache_bytes + overhead_margin`.
  - **Modo Híbrido MoE (`-cmoe`)**: lê proporção de tensores não-expert (ou aplica heurística calibrada de ~20% camadas densas + embeddings/head na GPU quando metadado de tensores não estiver completo) + `moe_cache_mib * 1 MiB` + `draft_bytes` + `(mmproj_bytes se !mmproj_cpu)` + `kv_cache_bytes` + margem na VRAM; o restante dos experts MoE entra na estimativa de RAM.
  - **Política de aviso (Constitution v4.0.0)**: `effective_reserve = vram_context_reserve_bytes.saturating_sub(vram_tolerance_bytes)`. Se `free_vram < estimated_vram + effective_reserve`, retorna `MemoryWarning::LowVram { deficit_bytes }` sem bloquear; falha NVML retorna `MemoryWarning::VramReadFailed` sem bloquear. Em RAM (`cpu_only` / `hybrid`), se `estimated_ram > free_ram`, retorna erro bloqueante `ApiErrorCode::RamInsufficient`.
- **Rationale**: Leitura direta do cabeçalho GGUF (formato binário simples: magic `GGUF`, versão, contadores e tabela de KV/tensores) em Rust puro não adiciona dependências pesadas, é 100% testável com buffers sintéticos em TDD e atinge precisão < 1 GB (SC-003).
- **Alternatives considered**:
  - Somente tamanho do `.gguf` (atual): falha completamente para Qwen 35B MoE e ignora KV cache de 128k.
  - Chamar `llama-server --dry-run`: lento, dependente de spawn externo a cada tecla no editor.

## 2. Detecção de Processo Externo Dono da Porta no Windows

- **Decision**: Criar trait `PortOwnerProbe` em `src-tauri/src/infra/port_probe.rs` com implementação Windows via `GetExtendedTcpTable` (`TCP_TABLE_OWNER_PID_LISTENER`, IPv4) da crate `windows` (já utilizada em `process_win.rs`) + resolução do nome do processo via `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` e `QueryFullProcessImageNameW`.
- **Rationale**: Nativo Win32 sem invocar `netstat`/`powershell` (respeita Princípio VII: zero scripts/shells em runtime), rápido (< 5 ms) e totalmente mockável via trait nos testes unitários e de integração.
- **Alternatives considered**:
  - Rodar `netstat -ano`: viola Princípio VII (spawn de ferramenta de shell) e é lento/frágil em parsing de locale.

## 3. Leitura de RAM Livre e Breakdown por Instância

- **Decision**: Estender `HostSystemStats` / `VramUpdatedPayload` para incluir `sys_ram_free_bytes` e um vetor `instance_memory: Vec<InstanceMemoryUsage>` (`profile_id`, `profile_name`, `port`, `vram_bytes`, `ram_bytes`). A leitura de VRAM por processo usa `nvmlDeviceGetComputeRunningProcesses` (já disponível via `nvml-wrapper`), com fallback para a estimativa da instância ativa quando NVML não reportar PID; a leitura de RAM por processo usa `sysinfo` (ou Win32 `GetProcessMemoryInfo`) pelo PID da instância.
- **Rationale**: Alimenta diretamente as barras segmentadas de VRAM e RAM do cabeçalho da tela Instâncias e os valores separados na bandeja sem cálculos duplicados no frontend.
- **Alternatives considered**:
  - Estimar tudo no frontend: divergiria do consumo real da GPU/RAM e não refletiria o processo real.

## 4. Causa do Congelamento de Logs e Arquitetura de Streaming

- **Decision**: Análise de `src/app/services/instances.store.ts` (linhas 88–94) e `shell-view.component.ts` revela dois gargalos combinados:
  1. Cada evento `instance:shell-line` chama `shellBuffers.update(...)` clonando um array de até 2000 elementos e um novo objeto mapa imediatamente a cada linha individual;
  2. A view renderiza todas as linhas filtradas no DOM sem virtual scroll e executa `scrollTop` a cada atualização, saturando a thread principal do WebView2 sob rajadas.
  **Solução**:
  - Acumular linhas recebidas em uma fila mutável no `InstancesStore` e fazer flush em lote uma vez por quadro via `requestAnimationFrame` (ou micro-janela de ~16 ms em testes), usando buffer circular por instância (limite configurável, ex. 5000 linhas em memória; arquivo em disco permanece intacto).
  - Usar `@angular/cdk/scrolling` (`CdkVirtualScrollViewport`) na `shell-view.component.ts` para renderizar apenas as linhas visíveis.
  - Detectar rolagem manual para cima (`scrollTop` distante do fundo) para pausar o auto-scroll, incrementando um contador de `pendingNewLines` e exibindo o rodapé "Pausado ao rolar · N linhas novas" + botão `Voltar ao vivo`.
  - Corrigir `infer_level` em `src-tauri/src/domain/log_classifier.rs` para identificar prefixos `W`/`WARN`/`warning` como `LogLevel::Warn` (antes de cair na regra genérica de `stderr`) e `E`/`ERROR`/`fatal`/`failed` como `LogLevel::Error`.
- **Rationale**: Mantém 60 fps mesmo com > 500 linhas/s, resolve a raiz do congelamento e elimina 100% dos falsos erros vermelhos em avisos do `llama.cpp`.
- **Alternatives considered**:
  - Throttle simples descartando linhas: perderia linhas de diagnóstico no terminal ao vivo.

## 5. Servidor HTTP da API Local em Loopback

- **Decision**: Adicionar servidor HTTP assíncrono leve em `src-tauri/src/app/local_api.rs` usando `axum` (ou `tiny_http`/`hyper` sobre `tokio`, já presente no projeto via Tauri) escutando exclusivamente em `127.0.0.1:{local_api_port}`, controlado por `CancellationToken` / oneshot channel para ligar, desligar ou trocar de porta dinamicamente ao salvar Configurações.
  - Endpoints: `GET /status`, `GET /status/:slug`, `POST /start/:slug`, `POST /stop/:slug`.
  - Resolução de `:slug`: casa por `profile.slug` (derivado determinístico em lowercase ASCII), `profile.id`, ou alias único (`principal` como alias especial para o perfil Principal ativo/padrão em `GET /status`, e `julia` casando com slug `julia-1-bf16` se prefixo único ou slug exato).
  - Troca de Principal via `POST /start/:slug`: passa `force_replace_principal = true` ao `InstanceManager`, que valida o novo perfil primeiro, para o Principal ativo (se houver) e sobe o novo retornando `{ stopped_profile, started_profile, status }`.
- **Rationale**: `tokio` já é o runtime assíncrono do Tauri 2; `axum` 0.8 (ou `hyper`) sobre `tokio::net::TcpListener::bind(("127.0.0.1", port))` garante binding estrito em loopback, shutdown limpo e testes de integração HTTP sem portas fixas (`port 0`).
- **Alternatives considered**:
  - Socket TCP manual com parser HTTP artesanal: frágil para headers/métodos e mais propenso a bugs de parsing.

## 6. Sincronização Automática da Bandeja (Pendência 1 do AGENTS.md)

- **Decision**: Em `TauriEventSink::refresh_tray()` (`src-tauri/src/app/events.rs`), em vez de emitir um evento `tray:sync-requested` sem listener, invocar diretamente a sincronização da bandeja (ou manter referência fraca/canal para `InstanceManager` + `AppHandle` em um task dedicado) sempre que `emit_instance_state` ou `emit_vram_updated` ocorrer. O menu e tooltip da bandeja passam a receber `VramStatusResponse` + `Vec<InstanceState>` para renderizar VRAM e RAM em linhas separadas e lista plana de perfis.
- **Rationale**: Elimina a pendência conhecida #1 de `AGENTS.md` de forma definitiva no backend Rust, sem depender de o frontend estar aberto ou visível.

## 7. Design System em Tema Claro Único, Fontes Offline e Angular Material + CDK

- **Decision**:
  - Adotar os tokens exatos extraídos de `docs/2.0.0/design/telas-redesign.html` em `src/styles.css` (tema claro único `--lsm-*`; remover dependência de tema escuro).
  - Extrair/bundlar `Plus Jakarta Sans` (weights 400/500/600/700) e `JetBrains Mono` (weights 400/500) em `public/fonts/` junto com `material-icons.woff2` (100% offline, CSP `font-src 'self'`).
  - Instalar `@angular/material`, `@angular/cdk` e Storybook (alinhados à Constitution v4.0.0) e usar `tauri-plugin-window-state` para persistir tamanho e posição da janela entre sessões.
  - Criar primitivas reutilizáveis em `src/app/ui/` (`action-button`, `status-pill`, `metric-bar`, `empty-state`, `icon`) e telas correspondentes ao mockup (`top-nav-bar`, `gpu-status-bar`, `instance-panel`, `profiles-view`, `shell-view`, `settings-view`, modais de fechamento/remanescentes/troca de Principal) com stories Storybook em tema claro.
- **Rationale**: Garante fidelidade pixel-a-pixel ao HTML aprovado, acessibilidade WCAG 2.1 AA com CDK overlays/virtual-scroll e conformidade integral com a Constitution v4.0.0.
