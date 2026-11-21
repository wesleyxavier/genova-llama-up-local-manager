# Phase 1 Data Model: Llama Server Manager

**Date**: 2026-11-18  
**Branch**: `001-llama-server-manager`  
**Spec**: [spec.md](./spec.md)

## 1. Entidades Principais

### 1.1 `Profile` (Perfil de Ativação)

Representa uma configuração nomeada e persistida para iniciar o `llama-server.exe`.

| Campo | Tipo | Obrigatório | Regras de Validação / Padrão |
|---|---|---|---|
| `id` | `String` (UUID v4 ou `"default"`) | Sim | Único; `"default"` é reservado para o perfil padrão |
| `name` | `String` | Sim | Não vazio (`1..=64` chars), único entre perfis (case-insensitive) |
| `is_default` | `bool` | Sim | `true` apenas para o perfil padrão; impede exclusão (FR-002) |
| `processing_mode` | `ProcessingMode` | Sim | `"gpu"` (padrão) ou `"cpu_only"` (FR-012a) |
| `executable_path` | `String` | Sim (na ativação) | Deve apontar para arquivo existente `.exe` no disco |
| `model_path` | `String` | Sim (na ativação) | Deve apontar para arquivo existente `.gguf` no disco |
| `context_size` | `u32` | Sim | Padrão `4096`; deve ser `>= 128` |
| `threads` | `Option<u16>` | Não | Opcional (`-t <N>`); quando definido, deve ser `>= 1` |
| `flash_attention` | `bool` | Sim | Padrão `false`; quando `true`, passa `--flash-attn on` |
| `host` | `String` | Sim | Padrão `"127.0.0.1"`; se diferente de `127.0.0.1`/`localhost`, exige `allow_network_exposure == true` |
| `allow_network_exposure` | `bool` | Sim | Padrão `false`; só vira `true` após confirmação explícita do usuário (FR-026) |
| `port` | `u16` | Sim | Padrão `8080`; faixa válida `1024..=65535` (ou `1..=65535` não privilegiada recomendada `>= 1024`) |
| `extra_args` | `Vec<String>` | Não | Lista de argumentos adicionais; **proibido** conter `-m`, `--model`, `-c`, `--ctx-size`, `-t`, `--threads`, `-fa`, `--flash-attn`, `--host`, `--port`, `-ngl`, `--n-gpu-layers`, `--metrics` (controlados pelos campos acima) |
| `created_at_utc` | `String` (ISO-8601) | Sim | Gerado na criação |
| `updated_at_utc` | `String` (ISO-8601) | Sim | Atualizado a cada edição |

#### Chave de Equivalência de Configuração (FR-010)

Dois perfis possuem **configuração idêntica** quando a tupla normalizada abaixo é igual (ignorando `id`, `name` e `port`):

```text
(
  canonical_path(executable_path),
  canonical_path(model_path),
  processing_mode,
  context_size,
  threads,
  flash_attention,
  normalized_host(host),
  normalized_extra_args(extra_args)
)
```

Se um perfil já possui instância ativa (`starting`, `active` ou `restarting`), qualquer tentativa de ativar outro perfil com a mesma chave canônica — mesmo em porta diferente — é bloqueada.

#### Restauração de Fábrica do Perfil Padrão (FR-002)

Restaura: `processing_mode = "gpu"`, `context_size = 4096`, `threads = None`, `flash_attention = false`, `host = "127.0.0.1"`, `allow_network_exposure = false`, `port = 8080`, `extra_args = []`, **preservando** `executable_path` e `model_path` já selecionados pelo usuário.

---

### 1.2 `ProcessingMode`

```text
enum ProcessingMode {
  Gpu,      // Passa "-ngl 999"; sujeito à guarda de VRAM (reserva >= 2 GiB)
  CpuOnly,  // Passa "-ngl 0"; sem uso de GPU e dispensa guarda de VRAM
}
```

---

### 1.3 `InstanceState` & `InstanceStatus` (Instância em Execução)

No máximo **1 instância** por `profile_id` (FR-009).

| Campo | Tipo | Descrição |
|---|---|---|
| `profile_id` | `String` | Referência ao `Profile` de origem |
| `profile_name` | `String` | Snapshot do nome para exibição na UI e bandeja |
| `port` | `u16` | Porta alocada para esta execução |
| `status` | `InstanceStatus` | Estado atual da máquina de estados |
| `activated_at_utc` | `Option<String>` | Data/hora exata em que `/health` respondeu `ok` |
| `activated_at_epoch_ms` | `Option<u64>` | Base para o relógio `HH:MM:SS` sem deriva no frontend |
| `restart_attempt` | `u8` | Tentativa atual (`0` quando saudável/parado; `1..=5` em reinício automático) |
| `max_restart_attempts` | `u8` | Fixo `5` (FR-018) |
| `last_exit_code` | `Option<i32>` | Código de saída do último encerramento inesperado |
| `last_error` | `Option<String>` | Mensagem compreensível da última falha (bloqueio VRAM, porta, timeout, 5 falhas) |
| `pid` | `Option<u32>` | PID do processo `llama-server.exe` atual |
| `model_size_bytes` | `Option<u64>` | Tamanho do arquivo `.gguf` usado na guarda de VRAM |
| `vram_snapshot` | `Option<VramSnapshot>` | Leitura de VRAM no momento da ativação |
| `reattached` | `bool` | `true` se reassumida após encerramento abrupto do app (sem pipes stdout/stderr anteriores) |
| `auto_restart_paused` | `bool` | `true` se o usuário pausou manualmente o ciclo de reinício automático |
| `telemetry` | `Option<InstanceTelemetry>` | Métricas locais em tempo real (`tokens_per_sec`, `ttft_ms`, `slots_active`, `slots_total`, `kv_cache_ratio`) |

### 1.3a `InstanceTelemetry` & `HostSystemStats`

| Entidade | Campo | Tipo | Descrição |
|---|---|---|---|
| `InstanceTelemetry` | `tokens_per_sec` | `f64` | Taxa de geração (`t/s`) via `/metrics` local |
| `InstanceTelemetry` | `ttft_ms` | `Option<f64>` | Latência média/TTFT estimada em `ms` |
| `InstanceTelemetry` | `slots_active` | `u16` | Quantidade de slots em processamento via `/slots` |
| `InstanceTelemetry` | `slots_total` | `u16` | Total de slots configurados |
| `InstanceTelemetry` | `kv_cache_ratio` | `f64` | Uso do KV cache (`0.0..=1.0`) |
| `HostSystemStats` | `gpu_temperature_c` | `Option<u32>` | Temperatura da GPU via NVML |
| `HostSystemStats` | `driver_version` | `Option<String>` | Versão do driver NVIDIA via NVML |
| `HostSystemStats` | `sys_ram_used_bytes` | `u64` | Memória RAM do host em uso (`sysinfo`) |
| `HostSystemStats` | `sys_ram_total_bytes` | `u64` | Memória RAM total do host (`sysinfo`) |
| `HostSystemStats` | `cpu_logical_cores` | `u16` | Núcleos lógicos de CPU disponíveis |

#### Máquina de Estados da Instância

```text
  [Stopped] ──(Ativar + Validação + Porta + Config única + Guarda VRAM OK)──> [Starting]
     ▲                                                                          │
     │                                               (/health == 200 ok) ───────┤
     │                                                                          ▼
     ├──(Parar concluído)── [Stopping] ◄──(Clique em Parar / Sair)────── [Active]
     │                                                                          │
     │                                   (Queda inesperada / Falha /health) ────┤
     │                                                                          ▼
     │                                                        [Restarting (attempt 1..=5)]
     │                                                                 │        │
     │                                  (Tentativa <= 5 & pré-checks OK)        │ (5 falhas ou
     │                                  ──> aguarda backoff ──> spawn ──┘       │  pré-check falha
     │                                                                          ▼  na 5ª tentativa)
     └──(Ativar novamente)─────────────────────────────────────────────────── [Error]
```

Regras da máquina de estados:
- `Starting` → `Active`: somente quando `/health` retorna HTTP `200` com `{"status":"ok"}`. Zera `restart_attempt = 0` e define `activated_at_utc` / `activated_at_epoch_ms`.
- `Starting` sem resposta saudável dentro de `startup_timeout_secs` (padrão `120 s`): encerra o processo e entra no fluxo de falha/tentativa (se ativação inicial falhar no timeout, conta como falha e pode seguir recuperação ou erro conforme política — ver regra abaixo: em ativação inicial disparada pelo usuário, falha antes de ficar saudável vai direto ou conta? Nota do FR-014/US3: "se isso não ocorrer dentro do tempo limite de inicialização, a tentativa MUST ser considerada falha"; se já estava em reinício, avança o contador; na 1ª tentativa inicial também pode tentar até 5 ou marcar falha se erro pré-spawn como VRAM/porta; **regra explícita**: erros de pré-condição antes do spawn — arquivo ausente, porta em uso, config duplicada, VRAM insuficiente na ativação manual — bloqueiam imediatamente sem entrar em `Restarting`; após spawn em `Starting` ou queda em `Active`, aplica até 5 tentativas de recuperação, e se durante o `Restarting` a VRAM passar a faltar, a tentativa falha e ao atingir 5 vai para `Error`!).
- `Active` → `Stopping` → `Stopped`: parada manual pelo usuário ou saída do app **nunca** dispara `Restarting`.

---

### 1.4 `VramSnapshot` & `VramGuardResult`

| Campo | Tipo | Descrição |
|---|---|---|
| `gpu_name` | `String` | Nome do dispositivo NVIDIA reportado pela NVML (ex.: `"NVIDIA GeForce RTX 3060"`) |
| `total_bytes` | `u64` | VRAM física total em bytes (ex.: ~12 GiB) |
| `used_bytes` | `u64` | VRAM usada atual (monitores, SO, apps, instâncias ativas) |
| `free_bytes` | `u64` | VRAM livre real reportada pelo driver |
| `model_size_bytes` | `u64` | Tamanho em bytes do arquivo `.gguf` selecionado |
| `context_reserve_bytes` | `u64` | Reserva mínima configurada (padrão e piso: `2 * 1024 * 1024 * 1024` = 2 GiB) |
| `projected_remaining_bytes` | `i64` | `free_bytes as i64 - model_size_bytes as i64` |
| `allowed` | `bool` | `projected_remaining_bytes >= context_reserve_bytes as i64` |

---

### 1.5 `ShellLine` (Entrada da Tela "Shell")

| Campo | Tipo | Descrição |
|---|---|---|
| `seq` | `u64` | Número sequencial monotônico por instância |
| `profile_id` | `String` | Instância/perfil de origem |
| `timestamp_utc` | `String` (ISO-8601) | Instante da captura da linha |
| `stream` | `"stdout" \| "stderr" \| "system"` | Canal de origem (`system` para eventos do gerenciador, ex.: código de saída / tentativa N de 5) |
| `level` | `"info" \| "warn" \| "error"` | Nível inferido |
| `text` | `String` | Conteúdo bruto da linha |
| `error_category` | `Option<ErrorCategory>` | Classificação de erro quando aplicável |

```text
enum ErrorCategory {
  ContextLimitExceeded, // Prioridade máxima
  OutOfMemory,
  ModelLoadFailed,
  PortInUse,
  ProcessExited,
}
```

---

### 1.6 `AppAlert` (Alerta Destacado)

| Campo | Tipo | Descrição |
|---|---|---|
| `id` | `String` (UUID) | Identificador único do alerta |
| `kind` | `"context_limit_exceeded" \| "restart_exhausted" \| "vram_blocked" \| "error"` | Tipo do alerta |
| `profile_id` | `String` | Perfil/instância afetada |
| `profile_name` | `String` | Nome legível da instância |
| `timestamp_utc` | `String` | Horário de ocorrência |
| `title` | `String` | Título curto (ex.: `"Limite de contexto ultrapassado"`) |
| `message` | `String` | Detalhe do evento |
| `guidance` | `Option<String>` | Orientação acionável (ex.: `"Aumente o tamanho de contexto (-c / --ctx-size) no perfil."`) |
| `acknowledged` | `bool` | Se o usuário dispensou o alerta na UI |

---

### 1.7 `AppSettings` (Configurações do App)

Persistido em `%APPDATA%\LlamaServerManager\config.json` com `schema_version: u32` (inicial `1`).

| Campo | Tipo | Padrão | Regra |
|---|---|---|---|
| `schema_version` | `u32` | `1` | Usado para migração com backup `.bak` antes de gravar novo formato |
| `autostart_enabled` | `bool` | `false` | Desativado por padrão (opt-in, FR-029) |
| `minimize_to_tray_on_close` | `bool` | `true` | Quando há instâncias ativas, fechar minimiza para bandeja (FR-028) |
| `max_shell_log_bytes` | `u64` | `10_485_760` (10 MB) | Mínimo `1_048_576` (1 MB); rotação local por instância (FR-024) |
| `max_rotated_files` | `u8` | `5` | Quantidade de arquivos rotacionados mantidos por instância (`1..=20`, FR-024) |
| `startup_timeout_secs` | `u32` | `120` | Faixa `15..=600` segundos (FR-014) |
| `vram_context_reserve_bytes` | `u64` | `2_147_483_648` (2 GiB) | Piso mínimo inegociável de `2_147_483_648` bytes (FR-012) |

---

### 1.8 `RuntimeInstanceRecord` (Detecção Pós-Crash — `runtime.json`)

Persistido em `%APPDATA%\LlamaServerManager\runtime.json` enquanto houver instâncias em execução.

| Campo | Tipo | Descrição |
|---|---|---|
| `profile_id` | `String` | Perfil associado |
| `profile_name` | `String` | Nome exibido no diálogo de recuperação |
| `pid` | `u32` | PID do processo `llama-server.exe` |
| `process_creation_time` | `u64` | `FILETIME` de criação do processo via Win32 `GetProcessTimes` (evita falso positivo por reuso de PID) |
| `port` | `u16` | Porta para checar `/health` |
| `started_at_utc` | `String` | Horário original de ativação |

## 2. Layout de Persistência Local (`%APPDATA%\LlamaServerManager\`)

```text
%APPDATA%\LlamaServerManager\
├── config.json            # AppSettings + lista de Profile (com schema_version)
├── config.json.bak        # Backup criado automaticamente antes de migrações de schema
├── runtime.json           # Instâncias ativas para recuperação pós-encerramento abrupto
├── app.log                # Log estruturado do próprio gerenciador (rotação simples)
└── logs\
    └── <profile_id>.log   # Saída da tela "shell" por instância (limite max_shell_log_bytes)
```
