# Phase 0 Research: Llama Server Manager

**Date**: 2026-11-18  
**Branch**: `001-llama-server-manager`  
**Spec**: [spec.md](./spec.md)

## 1. Leitura de VRAM Real no Windows (GPU Dedicada NVIDIA)

- **Decision**: Usar `nvml-wrapper` (carregamento dinâmico de `nvml.dll` em tempo de execução) atrás de uma trait `VramProvider` no backend Rust, consultando `nvmlDeviceGetMemoryInfo` para obter `total`, `used` e `free` em bytes.
- **Rationale**:
  - Lê exatamente a mesma telemetria de driver que `nvidia-smi` (já considerando memória reservada pelos monitores, desktop DWM, outras aplicações e instâncias ativas do `llama-server`), sem spawnar subprocessos nem piscar janelas de console.
  - Em Windows DCH/Standard, `nvml.dll` reside em `C:\Windows\System32\nvml.dll` ou `C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll`; o inicializador tentará o carregamento padrão e o fallback explícito em `NVSMI`.
  - Se `nvml.dll` não puder ser carregado ou falhar (driver indisponível/sem GPU NVIDIA), retorna `VramReadError`, bloqueando perfis no modo `GPU` com mensagem clara enquanto mantém perfis `Somente CPU` utilizáveis (alinhado ao Edge Case e FR-012/FR-012a).
  - A abstração `VramProvider` viabiliza testes unitários determinísticos (`MockVramProvider`) conforme o Princípio III (TDD).
- **Alternatives considered**:
  - *Executar `nvidia-smi.exe` via CLI*: adiciona latência de criação de processo, risco de flashing de console no Windows e parsing frágil de texto.
  - *DXGI (`IDXGIAdapter3::QueryVideoMemoryInfo`)*: requer boilerplate COM em `windows` crate e reporta orçamento de processo (`Budget`/`CurrentUsage`) em vez da memória livre física global do dispositivo com a mesma clareza que NVML. Pode ser considerado em versões futuras se houver suporte multi-vendor (AMD/Intel).

## 2. Modos de Processamento do `llama-server` (GPU Total vs. Somente CPU)

- **Decision**: Mapear o modo de processamento do perfil diretamente na lista de argumentos passada ao `llama-server.exe`:
  - Modo `GPU` (padrão): passa `-ngl 999` (garante descarregamento total de camadas na GPU; o usuário não configura `-ngl` manualmente).
  - Modo `Somente CPU`: passa `-ngl 0` (força execução 100% em CPU, sem uso de VRAM e sem acionar a guarda de VRAM).
- **Rationale**: Atende estritamente ao requisito FR-012a (sem divisão parcial entre GPU e CPU) e mantém a pré-visualização da linha de comando 100% transparente. Se o usuário tentar inserir `-ngl` ou `--n-gpu-layers` nos argumentos extras, a validação do perfil bloqueia o campo explicando que o controle é feito exclusivamente pelo seletor `GPU` / `Somente CPU`.
- **Alternatives considered**:
  - *Permitir `-ngl` livre em argumentos extras*: violaria o FR-012a ao possibilitar divisão parcial GPU+CPU.

## 3. Gerenciamento de Processos, Árvore de Processos e Recuperação Pós-Crash (Windows)

- **Decision**:
  1. Iniciar `llama-server.exe` diretamente via `std::process::Command` / `tokio::process::Command` com lista de argumentos (`args(&Vec<String>)`), flag `CREATE_NO_WINDOW` (`0x08000000`), `stdin(Stdio::null())`, `stdout(Stdio::piped())` e `stderr(Stdio::piped())`.
  2. Associar cada processo filho a um **Windows Job Object** individual (`CreateJobObjectW` + `AssignProcessToJobObject`) **sem** `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`. Ao executar **Parar** ou **Sair**, chamar `TerminateJobObject` (encerrando toda a árvore de processos sem deixar órfãos).
  3. Persistir metadados de instâncias em execução (`runtime.json`: `profile_id`, `pid`, `process_creation_time`, `port`, `started_at_iso`) de forma atômica. Na inicialização do app, verificar se algum PID registrado ainda existe com o mesmo `creation_time` (via Win32 `GetProcessTimes`) e responde em `/health`; se existir, abrir fluxo de decisão **Encerrar** vs. **Reassumir controle** (FR-031).
- **Rationale**: Se `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` estivesse ativo, um crash do Tauri mataria os `llama-server.exe` antes da reabertura, tornando impossível a opção de "reassumir controle" exigida pelo FR-031. Usar Job Object com `TerminateJobObject` explícito garante encerramento limpo da árvore inteira no **Parar** e no **Sair**, enquanto preserva os processos em caso de encerramento abrupto do gerenciador para detecção na reabertura.
- **Alternatives considered**:
  - *`KILL_ON_JOB_CLOSE` ativado*: impossibilita reassumir instâncias após encerramento abrupto (FR-031).
  - *`taskkill /F /T /PID` externo*: depende de subprocesso externo e não tem garantia atômica de PID reutilizado antes do kill.

## 4. Verificação de Saúde (`/health`) e Exclusividade de Porta

- **Decision**:
  - Antes do spawn, verificar conflito de porta em duas camadas: (a) nenhuma instância gerenciada em estado `starting`, `active`, `restarting` ou `stopping` usa a mesma porta; (b) `TcpListener::bind((host, port))` (e `127.0.0.1:port` quando host for `0.0.0.0`) para garantir que nenhum processo externo ocupa a porta.
  - Durante o estado `starting` / `restarting`, fazer polling local a cada `500 ms` em `http://127.0.0.1:<port>/health` (com cliente HTTP local sem proxy, `no_proxy()`), exigindo HTTP `200` com payload `{"status":"ok"}`. Timeout configurável (padrão `120 s`).
  - Enquanto `active`, manter heartbeat periódico em `/health` (a cada `2 s`) em conjunto com o monitoramento do handle do processo (`child.wait()`).
- **Rationale**: Garante que o status `ativo` só aparece quando o modelo terminou de carregar na VRAM (FR-014) e impede que proxies corporativos ou variáveis de ambiente interceptem chamadas `127.0.0.1` (Princípio V: 100% local/offline).
- **Alternatives considered**:
  - *Apenas verificar abertura da porta TCP*: o `llama-server` abre a porta HTTP antes de concluir o carregamento do modelo (retornando `503 {"status":"loading model"}`), o que marcaria `ativo` prematuramente.

## 5. Classificação de Logs e Detecção de Estouro de Contexto na Tela "Shell"

- **Decision**:
  - Capturar `stdout` e `stderr` em tasks Tokio dedicadas (`BufReader::lines()`), enviando cada linha imediatamente ao frontend via evento Tauri (`instance:shell-line`) e gravando no buffer circular em memória + arquivo local rotacionado por instância (`logs/<profile_id>.log`, padrão 10 MB).
  - Classificador determinístico (`classify_line`) baseado em padrões observados no `llama.cpp` / `llama-server`:
    1. **`ContextLimitExceeded` (prioridade máxima)**: padrões como `"exceeds the available context size"`, `"context size has been exceeded"`, `"n_ctx"` associado a erro/slot overflow, `"prompt is too long"`, HTTP 400 de contexto no log do servidor. Dispara evento `alert:triggered` + notificação do Windows (se janela oculta) com nome da instância, horário e orientação para aumentar `-c` / `--ctx-size`.
    2. **`OutOfMemory`**: `"out of memory"`, `"cudaMalloc failed"`, `"failed to allocate"`, `"GGML_ASSERT.*VRAM"`, `"insufficient memory"`.
    3. **`ModelLoadFailed`**: `"failed to load model"`, `"error loading model"`, `"invalid magic"`, `"unknown model architecture"`.
    4. **`PortInUse`**: `"failed to bind"`, `"address already in use"`, `"couldn't bind"`.
    5. **`ProcessExited`**: gerado no encerramento inesperado com o código de saída (`exit code`).
- **Rationale**: Streaming direto por eventos atende ao SLA de < 1 s na tela "shell" (SC-004) e < 2 s para alerta de contexto (SC-003). Manter o classificador como função pura em Rust facilita testes unitários com amostras reais de log (Princípio III).
- **Alternatives considered**:
  - *Polling de arquivo de log pelo frontend*: proibido explicitamente pelas restrições técnicas da constituição e introduz latência.

## 6. Relógio de Tempo Ativo (`HH:MM:SS`) sem Deriva

- **Decision**: O backend emite o instante exato em que a instância entra em `active` (`activated_at_utc` em ISO-8601 + `activated_at_epoch_ms` em `u64`). O frontend calcula `elapsed = Math.max(0, Date.now() - activated_at_epoch_ms)` a cada `250 ms` e formata em `HH:MM:SS`.
- **Rationale**: Contadores incrementais (`seconds++` em `setInterval(1000)`) sofrem deriva quando a aba/WebView é desacelerada em segundo plano ou ao restaurar da bandeja. Calcular a diferença contra o timestamp real garante divergência próxima a 0 s após horas de execução (SC-009).
- **Alternatives considered**:
  - *Tick emitido pelo Rust a cada 1 s via IPC*: gera tráfego IPC desnecessário; basta enviar `activated_at_epoch_ms` na mudança de estado.

## 7. Integração Tauri 2.x, Capabilities Mínimas e Plugins Windows

- **Decision**:
  - Stack: Tauri `2.x` (`tray-icon` feature habilitada no crate `tauri`), **Angular 22** (standalone
    components, Signals, arquitetura zoneless; `ng serve` em `http://localhost:4200` no dev e
    `dist/llama-server-manager/browser` no build) + TypeScript `6.0+` (`strict`).
  - Plugins Tauri oficiais restritos a:
    - `tauri-plugin-dialog`: seletor nativo de arquivos (`llama-server.exe`, `.gguf`) e destino de exportação de shell logs;
    - `tauri-plugin-notification`: alertas do Windows quando a janela estiver minimizada na bandeja;
    - `tauri-plugin-autostart`: configuração opt-in de inicialização com o Windows (desativado por padrão).
  - **Nenhuma** permissão de `fs` ou `shell` exposta ao frontend em `src-tauri/capabilities/default.json`. Toda leitura/escrita de configuração, verificação de existência de arquivos e execução de processos ocorre exclusivamente via comandos Rust tipados.
- **Rationale**: Cumpre o Princípio VII (capabilities mínimas e superfície auditável) e o Princípio VI (bandeja, minimizar ao fechar, encerrar tudo ao sair, autostart opt-in).
## 8. Telemetria Local (`t/s`, `TTFT`, `Slots`, GPU Temp, Sys RAM) e KV Cache

- **Decision**:
  - Iniciar `llama-server.exe` com `--metrics` habilitado para expor `GET http://127.0.0.1:<port>/metrics` (Prometheus text: `llamacpp:predicted_tokens_seconds`, `llamacpp:prompt_tokens_seconds`, `llamacpp:kv_cache_usage_ratio`) e `GET http://127.0.0.1:<port>/slots` (slots alocados/ativos).
  - Limpar KV cache sob demanda (ex.: botão no alerta/toast de estouro de contexto) via `POST http://127.0.0.1:<port>/slots/{id}?action=erase`.
  - Ler temperatura e versão do driver via `nvml-wrapper` (`device.temperature(TemperatureSensor::Gpu)` e `nvml.sys_driver_version()`) e RAM do sistema / núcleos de CPU via crate `sysinfo` (100% local).
- **Rationale**: Usa exclusivamente endpoints loopback locais do próprio servidor gerenciado (`no_proxy`) e leituras locais de SO/driver, mantendo privacidade offline (Princípio V).

## 9. Testes End-to-End (E2E) no Windows para Tauri 2.x

- **Decision**: Adotar testes E2E em duas camadas complementares:
  1. **E2E de backend/processo (`cargo test`)**: usando o binário compilado `fake_llama_server` (simulando `/health`, `/metrics`, `/slots`, `stdout`/`stderr`, erro de contexto e crashes) para testar todo o ciclo de vida real no Windows (Job Objects, portas, 5 tentativas de reinício, `runtime.json`).
  2. **E2E Desktop UI completo (`WebdriverIO` + `@wdio/tauri-service`)**: executa o aplicativo Tauri compilado no **Microsoft Edge WebView2** real do Windows, conduzindo cenários ponta a ponta na UI contra o `fake_llama_server` (criação/edição de perfil, ativar/parar, relógio `HH:MM:SS`, tela "shell" + alerta de contexto, bloqueio de VRAM e configurações).
- **Rationale**: Playwright padrão não targets WebView2 nativo de Tauri sem gambiarras CDP; `@wdio/tauri-service` é a solução oficial do ecossistema Tauri 2 e sincroniza automaticamente `msedgedriver` com a versão instalada do WebView2 no Windows.
- **Alternatives considered**:
  - *Playwright via `connectOverCDP`*: requer porta de depuração manual e não suporta helpers nativos de IPC Tauri.
  - *Somente testes unitários Vitest*: validam componentes Angular isolados, mas não testam a ponte WebView2 ↔ IPC Rust ↔ processos Windows de ponta a ponta.

## 10. Design System e Backup `.zip`

- **Decision**: Adotar o tema escuro `Fluent Telemetry` (`fluent_telemetry/DESIGN.md`, tokens `#0b1326`, `#131b2e`, `#38bdf8`, `#56e5a9`, `#ffb4ab`, `Inter` + `JetBrains Mono` com `tabular-nums`) e a crate `zip` em Rust para exportar/restaurar pacotes locais de backup (`config.json` + perfis).
- **Rationale**: Alinha o visual às 11 telas aprovadas mantendo toda manipulação de arquivos protegida no backend Rust (Princípio VII).
