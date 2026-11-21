# Contracts: Tauri IPC & `llama-server` Process Interface

**Date**: 2026-11-18  
**Branch**: `001-llama-server-manager`  
**Spec**: [spec.md](../spec.md) | **Data Model**: [data-model.md](../data-model.md)

## 1. Tauri Commands (`invoke` — Frontend → Backend Rust)

Todas as operações privilegiadas (sistema de arquivos, leitura de VRAM, gerenciamento de processos,
persistência e bandeja) passam exclusivamente por comandos Rust tipados. Todos retornam
`Result<T, ApiError>`.

```ts
export interface ApiError {
  code:
    | "VALIDATION_ERROR"
    | "PROFILE_NOT_FOUND"
    | "DEFAULT_PROFILE_PROTECTED"
    | "DUPLICATE_PROFILE_NAME"
    | "INSTANCE_ALREADY_ACTIVE"
    | "DUPLICATE_ACTIVE_CONFIG"
    | "PORT_IN_USE"
    | "VRAM_READ_FAILED"
    | "VRAM_INSUFFICIENT"
    | "FILE_NOT_FOUND"
    | "PROCESS_SPAWN_FAILED"
    | "STORAGE_ERROR";
  field?: string; // Campo inválido em formulários (ex.: "port", "executable_path")
  message: string; // Mensagem legível em pt-BR
  details?: Record<string, unknown>; // Ex.: VRAM necessária, livre e instâncias ocupando VRAM
}
```

### 1.1 Perfis e Pré-visualização

| Comando | Entrada | Saída | Regras / Erros |
|---|---|---|---|
| `list_profiles` | `—` | `Profile[]` | Sempre inclui o perfil padrão (`is_default: true`). |
| `create_profile` | `CreateProfileInput` | `Profile` | Valida campos (FR-005); proíbe flags reservadas em `extra_args`. |
| `duplicate_profile` | `{ source_id: string; new_name: string; new_port: number }` | `Profile` | Cria cópia editável com `is_default: false`. |
| `update_profile` | `UpdateProfileInput` | `Profile` | Bloqueia se instância do perfil estiver ativa ou em transição. |
| `delete_profile` | `{ id: string }` | `void` | Retorna `DEFAULT_PROFILE_PROTECTED` se `is_default === true`; bloqueia se ativo. |
| `restore_default_profile` | `—` | `Profile` | Restaura valores de fábrica preservando `executable_path` e `model_path` (FR-002). |
| `preview_profile_command` | `{ profile: ProfileInput }` | `CommandPreview` | Retorna `{ executable, args, display_line }` sem executar nada (FR-006). |

### 1.2 Instâncias, VRAM e Ciclo de Vida

| Comando | Entrada | Saída | Regras / Erros |
|---|---|---|---|
| `list_instances` | `—` | `InstanceState[]` | Snapshot inicial do estado de todas as instâncias. |
| `get_vram_status` | `—` | `VramInfoResult` | Retorna leitura atual (`gpu_name`, `total_bytes`, `used_bytes`, `free_bytes`, `gpu_temperature_c`, `driver_version`) + `HostSystemStats` ou erro descritivo. |
| `start_instance` | `{ profile_id: string }` | `InstanceState` | Executa em ordem: validação de arquivos → 1 por perfil → config única → porta livre → guarda VRAM (se `Gpu`) → spawn sem shell → inicia polling `/health`. |
| `stop_instance` | `{ profile_id: string }` | `InstanceState` | Encerra árvore de processos via Job Object; marca parada manual (não dispara reinício automático). |
| `restart_instance` | `{ profile_id: string }` | `InstanceState` | Para instância atual e executa `start_instance` (revalidando porta e VRAM). |
| `test_instance_health` | `{ profile_id: string }` | `HealthCheckResult` | Verificação sob demanda de `GET /health` retornando código HTTP, status JSON e latência em ms. |
| `erase_slot_kv_cache` | `{ profile_id: string; slot_id?: number }` | `{ id_slot: number; n_erased: number }` | Executa `POST /slots/{id}?action=erase` localmente na instância afetada. |
| `skip_restart_backoff` | `{ profile_id: string }` | `InstanceState` | Cancela espera atual do backoff e inicia imediatamente a próxima tentativa de reinício. |
| `toggle_auto_restart_pause` | `{ profile_id: string; paused: boolean }` | `InstanceState` | Pausa ou retoma o supervisor de reinício automático durante `Restarting`. |
| `clear_instance_error` | `{ profile_id: string; retry_now?: boolean }` | `InstanceState` | Limpa estado `Error` (`5/5` falhas), zera `restart_attempt` e opcionalmente tenta ativar novamente. |
| `increase_context_and_restart` | `{ profile_id: string; new_context_size: number }` | `InstanceState` | Atualiza `context_size` no perfil e reinicia a instância (atalho do alerta de estouro de contexto). |

### 1.3 Tela "Shell", Alertas e Configurações

| Comando | Entrada | Saída | Regras / Erros |
|---|---|---|---|
| `get_shell_history` | `{ profile_id: string; limit?: number }` | `ShellLine[]` | Carrega histórico recente do buffer/arquivo local para abrir a tela "shell". |
| `clear_shell_history` | `{ profile_id: string }` | `void` | Limpa buffer/arquivo local daquela instância. |
| `export_shell_logs` | `{ profile_id: string; target_path: string }` | `void` | Grava texto plano no caminho selecionado via diálogo nativo. |
| `acknowledge_alert` | `{ alert_id: string }` | `void` | Marca alerta como reconhecido na UI. |
| `get_settings` | `—` | `AppSettings` | Retorna configurações persistidas. |
| `update_settings` | `AppSettings` | `AppSettings` | Valida piso `vram_context_reserve_bytes >= 2 GiB`; sincroniza `autostart` plugin. |
| `open_data_folder` | `—` | `void` | Abre `%APPDATA%\LlamaServerManager\` no Windows Explorer. |
| `clean_old_logs` | `—` | `{ deleted_files: number; freed_bytes: number }` | Remove arquivos de log rotacionados antigos preservando os logs ativos. |
| `export_backup_zip` | `{ target_path: string }` | `void` | Gera pacote `.zip` com `config.json` (perfis e configurações). |
| `import_backup_zip` | `{ source_path: string }` | `{ profiles_count: number }` | Valida schema, cria `.bak` atual e restaura perfis/configurações do `.zip`. |

### 1.4 Recuperação Pós-Encerramento Abrupto (FR-031)

| Comando | Entrada | Saída | Regras / Erros |
|---|---|---|---|
| `get_orphan_instances` | `—` | `OrphanInstanceInfo[]` | Lista instâncias remanescentes detectadas em `runtime.json` ainda vivas. |
| `resolve_orphan_instance` | `{ profile_id: string; action: "terminate" \| "reattach" }` | `InstanceState` | `"terminate"` mata o processo remanescente; `"reattach"` reassume controle (`/health`, relógio e botão Parar). |

## 2. Tauri Events (Streaming — Backend Rust → Frontend Angular 22)

| Evento | Payload | Frequência / Gatilho |
|---|---|---|
| `instance:state-changed` | `InstanceState` | Em toda transição de status (`stopped`, `starting`, `active`, `restarting`, `error`, `stopping`). |
| `instance:shell-line` | `ShellLine` | Streaming imediato por linha recebida em `stdout`/`stderr` ou evento do gerenciador (< 1 s). |
| `alert:triggered` | `AppAlert` | Imediato ao detectar `ContextLimitExceeded`, esgotamento de 5 tentativas ou bloqueio crítico. |
| `vram:updated` | `{ vram: VramSnapshot \| null; host_stats: HostSystemStats }` | Após ativação/parada de instância e atualização periódica de telemetria local. |
| `telemetry:updated` | `{ profile_id: string; telemetry: InstanceTelemetry }` | A cada `2 s` para instâncias `Active` via `/metrics` e `/slots` locais. |
| `recovery:orphans-found` | `OrphanInstanceInfo[]` | Emitido na inicialização se houver instâncias remanescentes do `runtime.json`. |

## 3. Contrato Externo com `llama-server.exe`

### 3.1 Construção da Lista de Argumentos (Sem Shell)

```text
Binário: <profile.executable_path>
Argumentos (Vec<String>):
  -m <profile.model_path>
  -c <profile.context_size>
  -ngl <999 se ProcessingMode::Gpu | 0 se ProcessingMode::CpuOnly>
  [-t <profile.threads>]        (se Some)
  [--flash-attn on]             (se flash_attention == true)
  --host <profile.host>
  --port <profile.port>
  --metrics
  ...<profile.extra_args>
```

### 3.2 Verificação de Saúde, Telemetria e KV Cache HTTP Local

- **Saúde (`GET /health`)**: `http://127.0.0.1:<port>/health` (sem proxy; timeout `1 s`).
  - `Active`: HTTP `200 OK` com `"status": "ok"`.
  - `Starting`/`Restarting`: HTTP `503` (`{"status": "loading model"}`) ou erro de conexão dentro de `startup_timeout_secs`.
  - Falha: `{"status": "error"}`, término do processo ou estouro de `startup_timeout_secs`.
- **Telemetria (`GET /metrics`, `GET /slots`)**: consultas locais em `127.0.0.1:<port>` (sem proxy) para taxa `t/s`, latência e contagem de slots.
- **Limpeza de KV Cache (`POST /slots/{id}?action=erase`)**: chamada local sob demanda pelo usuário.
