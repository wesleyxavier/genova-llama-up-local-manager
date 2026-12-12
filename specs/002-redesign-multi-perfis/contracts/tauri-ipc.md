# Contrato IPC (Tauri Commands & Events) — v2.0.0

**Alinhamento**: atualizar simultaneamente `src-tauri/src/app/commands.rs`, `src-tauri/src/lib.rs` (`generate_handler!`), `src/app/types/ipc.ts`, `src/app/services/tauri-client.service.ts` e `specs/001-llama-server-manager/contracts/tauri-ipc.md`.

**Convenções**: structs/enums serializam em `snake_case`; parâmetros de `invoke` usam `camelCase`.

---

## 1. Novos Comandos Tauri (`#[tauri::command]`)

| Comando | Parâmetros (`camelCase`) | Retorno | Descrição |
| --- | --- | --- | --- |
| `estimate_profile_memory` | `{ profile: ProfileInput }` | `MemoryEstimate` | Calcula breakdown de VRAM e RAM para um perfil (salvo ou em edição) contra hardware atual. |
| `inspect_port_owner` | `{ port: number }` | `PortOwnerInfo \| null` | Identifica PID e nome do processo que ocupa a porta TCP em loopback/local. |
| `suggest_next_port` | `{ role: ProfileRole }` | `number` | Retorna porta padrão da função (`11435`/`11436`/`11437`) ou a próxima porta livre não usada por perfis existentes. |
| `increase_context_and_restart` | `{ profileId: string, newContextSize: number }` | `InstanceState` | Valida novo contexto contra estimativa de memória/RAM antes de atualizar o perfil e reiniciar a instância ativa. |

## 2. Comandos Existentes Atualizados

| Comando | Mudança |
| --- | --- |
| `create_profile`, `update_profile`, `preview_profile_command` | Aceitam `ProfileInput` estendido (campos v2 definidos em `data-model.md`). |
| `start_instance` | Parâmetros: `{ profileId: string, forceReplacePrincipal?: boolean }`. Quando `forceReplacePrincipal` é `false`/omitido e outro `principal` está ativo, retorna `PRINCIPAL_ALREADY_ACTIVE` com detalhes do perfil ativo. |
| `update_settings` | Aceita `AppSettings` v2 (`global_executable_path`, `vram_tolerance_bytes`, `local_api_enabled`, `local_api_port`); aplica hot-reload do servidor HTTP da API local. |
| `get_vram_status` | Retorna `VramStatusResponse` estendido com `host_stats.sys_ram_free_bytes` e `instance_memory: InstanceMemoryUsage[]`. |

## 3. Eventos Tauri Atualizados

| Evento | Payload | Mudança v2 |
| --- | --- | --- |
| `vram:updated` | `VramUpdatedPayload` | Inclui `host_stats.sys_ram_free_bytes` e `instance_memory: InstanceMemoryUsage[]` (por instância ativa) para barras segmentadas e bandeja. |
| `instance:state-changed` | `InstanceState` | Inclui `role`, `slug`, `context_size`, `memory_warning`, `external_port_owner`, `vram_used_bytes`, `ram_used_bytes`. |
| `alert:triggered` | `AppAlert` | Passa a emitir `vram_blocked` (usado como alerta de aviso de VRAM baixa/indisponível) além de `context_limit_exceeded`, `restart_exhausted`, `error`. |
| `instance:shell-line` | `ShellLine` | Sem quebra de schema; classificação corrigida (`W` → `warn`, `E` → `error`). |
| `telemetry:updated` | `TelemetryUpdatedPayload` | Mantido. |
| `recovery:orphans-found` | `OrphanInstanceInfo[]` | Exclui perfis `start_with_app == true` já reassumidos automaticamente. |
| `app:confirm-close-requested` | `void` | Mantido. |

> **Nota sobre bandeja**: o evento órfão `tray:sync-requested` deixa de ser necessário; a sincronização da bandeja acontece diretamente no backend Rust em toda mudança de instância ou memória.

## 4. Novos `ApiErrorCode` (`SCREAMING_SNAKE_CASE`)

Além dos códigos v1 (`VALIDATION_ERROR`, `PROFILE_NOT_FOUND`, `DEFAULT_PROFILE_PROTECTED`, `DUPLICATE_PROFILE_NAME`, `INSTANCE_ALREADY_ACTIVE`, `DUPLICATE_ACTIVE_CONFIG`, `PORT_IN_USE`, `VRAM_READ_FAILED`, `VRAM_INSUFFICIENT`, `FILE_NOT_FOUND`, `PROCESS_SPAWN_FAILED`, `STORAGE_ERROR`), entram:

- `PORT_IN_USE_EXTERNAL`: porta ocupada por processo fora do app (`details: { port, pid, process_name }`).
- `RAM_INSUFFICIENT`: pesos em RAM excedem a RAM livre (`details: { estimated_ram_bytes, free_ram_bytes, deficit_bytes }`).
- `PRINCIPAL_ALREADY_ACTIVE`: outro perfil Principal está ativo e `force_replace_principal` não foi confirmado (`details: { active_profile_id, active_profile_name, port }`).
- `LOCAL_API_BIND_FAILED`: falha ao iniciar a API local na porta configurada (`details: { port, reason }`).
