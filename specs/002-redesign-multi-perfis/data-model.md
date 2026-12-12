# Data Model: Redesign Visual e Multi-Perfis v2.0.0

**Feature**: `specs/002-redesign-multi-perfis` | **Schema Version**: `CURRENT_SCHEMA_VERSION = 2`

Este documento é a fonte canônica de entidades, tipos, restrições de campo, migração de schema e transições de estado.

---

## 1. Enums de Domínio (`snake_case` no JSON)

### `ProfileRole`
- `principal` — porta padrão `11435`, exclusivo (máx. 1 ativo por vez).
- `auxiliary` — porta padrão `11436`, `start_with_app` padrão `true`.
- `embedding` — porta padrão `11437`, exibe campos de embedding e oculta geração.

### `ProcessingMode`
- `gpu` — emite `-ngl 999`.
- `cpu_only` — emite `-ngl 0`.
- `hybrid` — emite `-ngl 999`, `-cmoe` (ou `--cpu-moe`) e `--moe-cache-mib <N>`.

### `KvCacheType`
- `f16` | `bf16` | `q8_0` | `q4_0`

### `FitMode`
- `on` | `off`

### `LoadMode`
- `auto` | `mmap` | `none`

### `PoolingType`
- `none` | `mean` | `cls` | `last` | `rank`

### `MemoryEstimateStatus`
- `ok`
- `vram_low_warning` (aviso âmbar não-bloqueante)
- `vram_unavailable_warning` (aviso âmbar não-bloqueante)
- `ram_insufficient` (bloqueante em `cpu_only` e `hybrid`)

---

## 2. Entidades Principais

### `Profile`

| Campo | Tipo | Obrigatório | Restrições / Regras | Flag `llama-server` |
| --- | --- | --- | --- | --- |
| `id` | `string` | Sim | UUID v4 ou `"default"` (perfil padrão não excluível) | — |
| `slug` | `string` | Sim | Derivado único `[a-z0-9-]`, máx. 64 chars (gerado do nome se vazio) | — |
| `name` | `string` | Sim | 1..=64 chars, único (case-insensitive); somente leitura no `default` | — |
| `is_default` | `bool` | Sim | `true` apenas para `id == "default"` | — |
| `role` | `ProfileRole` | Sim | Padrão `principal` | — |
| `start_with_app` | `bool` | Sim | Padrão `true` para `auxiliary`, `false` para demais | — |
| `processing_mode` | `ProcessingMode` | Sim | `gpu`, `cpu_only`, `hybrid` | `-ngl`, `-cmoe` |
| `executable_path` | `Option<string>` | Não | Se `None`/vazio, herda `AppSettings.global_executable_path` | executável |
| `model_path` | `string` | Sim | Caminho `.gguf` existente no spawn | `-m` |
| `alias` | `Option<string>` | Não | 1..=128 chars se preenchido; omitido se vazio | `--alias` |
| `moe_cache_mib` | `Option<u32>` | Condicional | Obrigatório se `processing_mode == hybrid` (≥ 256 MiB, ex.: `4864`) | `--moe-cache-mib` |
| `draft_model_path` | `Option<string>` | Não | Se preenchido, arquivo `.gguf` MUST existir no spawn | `--model-draft` |
| `draft_ngl` | `Option<u16>` | Não | Emitido se `draft_model_path` presente (padrão `999` quando omitido e modo != `cpu_only`) | `-ngld` |
| `spec_type` | `Option<string>` | Não | Ex.: `draft-mtp`, `ngram-map-k4v`; omitido se vazio | `--spec-type` |
| `spec_draft_n_max` | `Option<u16>` | Não | 1..=64 se preenchido; omitido se vazio | `--spec-draft-n-max` |
| `mmproj_path` | `Option<string>` | Não | Se preenchido, arquivo `.gguf` MUST existir no spawn | `--mmproj` |
| `mmproj_cpu` | `bool` | Sim | Padrão `false`; se `true` e `mmproj_path` preenchido, emite flag | `--no-mmproj-offload` |
| `context_size` | `u32` | Sim | ≥ 128 | `-c` |
| `parallel` | `Option<i16>` | Não | `None` omite flag; se preenchido: `-1` ou `1..=64` | `--parallel` |
| `fit` | `Option<FitMode>` | Não | `None` omite flag; `on` → `--fit on`, `off` → `--fit off` | `--fit` |
| `flash_attention` | `bool` | Sim | Se `true`, emite `-fa on` | `-fa` |
| `warmup` | `bool` | Sim | Padrão `true`; se `false`, emite `--no-warmup` | `--no-warmup` |
| `batch_size` | `Option<u32>` | Não | 1..=65536 se preenchido (disponível em qualquer função) | `-b` |
| `ubatch_size` | `Option<u32>` | Não | 1..=65536 se preenchido (disponível em qualquer função) | `-ub` |
| `cache_type_k` | `Option<KvCacheType>` | Não | `None` omite flag | `--cache-type-k` |
| `cache_type_v` | `Option<KvCacheType>` | Não | `None` omite flag | `--cache-type-v` |
| `reasoning_budget` | `Option<i32>` | Não | `None` omite flag; `-1`, `0` ou `>= 1` | `--reasoning-budget` |
| `reasoning_preserve` | `Option<bool>` | Não | `None` omite flag; `Some(false)` emite `--no-reasoning-preserve` | `--no-reasoning-preserve` |
| `temp` | `Option<f32>` | Não | `None` omite flag; `0.0..=2.0` | `--temp` |
| `top_p` | `Option<f32>` | Não | `None` omite flag; `0.0..=1.0` | `--top-p` |
| `top_k` | `Option<u32>` | Não | `None` omite flag; `0..=1000` | `--top-k` |
| `threads` | `Option<u16>` | Não | `None` omite flag; `1..=256` | `-t` |
| `seed` | `Option<i64>` | Não | `None` omite flag; opcional | `--seed` |
| `jinja` | `bool` | Sim | Padrão `false`; se `true`, emite `--jinja` | `--jinja` |
| `load_mode` | `Option<LoadMode>` | Não | `None` omite flag | `--load-mode` |
| `pooling` | `Option<PoolingType>` | Não | Apenas para `role == embedding`; sem padrão oculto | `--pooling` |
| `host` | `string` | Sim | Não vazio; fora de loopback exige `allow_network_exposure == true` | `--host` |
| `allow_network_exposure` | `bool` | Sim | Obrigatório `true` se `host` não for `127.0.0.1` / `localhost` / `::1` | — |
| `port` | `u16` | Sim | `1024..=65535` | `--port` |
| `extra_args` | `Vec<string>` | Sim | Proibido conter flags de `RESERVED_FLAGS` | args livres |
| `created_at_utc` | `string` | Sim | ISO 8601 UTC | — |
| `updated_at_utc` | `string` | Sim | ISO 8601 UTC | — |

> **Regra de `role == embedding`**: emite `--embedding` automaticamente e ignora/omite campos de geração (`reasoning_budget`, `reasoning_preserve`, `temp`, `top_p`, `top_k`, `jinja`, `spec_type`, `spec_draft_n_max`, `draft_model_path`).

> **`RESERVED_FLAGS` completas (v2)**:
> `-m`, `--model`, `-c`, `--ctx-size`, `-t`, `--threads`, `-fa`, `--flash-attn`, `--host`, `--port`, `-ngl`, `--n-gpu-layers`, `--metrics`, `-cmoe`, `--cpu-moe`, `--moe-cache-mib`, `--model-draft`, `-md`, `-ngld`, `--n-gpu-layers-draft`, `--spec-type`, `--spec-draft-n-max`, `--mmproj`, `--no-mmproj-offload`, `--parallel`, `-np`, `--fit`, `--no-warmup`, `-b`, `--batch-size`, `-ub`, `--ubatch-size`, `--cache-type-k`, `-ctk`, `--cache-type-v`, `-ctv`, `--reasoning-budget`, `--no-reasoning-preserve`, `--temp`, `--top-p`, `--top-k`, `--seed`, `-s`, `--jinja`, `--load-mode`, `--alias`, `-a`, `--embedding`, `--embeddings`, `--pooling`.

---

### `AppSettings`

| Campo | Tipo | Padrão | Restrições |
| --- | --- | --- | --- |
| `schema_version` | `u32` | `2` | `CURRENT_SCHEMA_VERSION = 2` |
| `global_executable_path` | `string` | `""` | Caminho global do `llama-server.exe` |
| `autostart_enabled` | `bool` | `false` | Opt-in Windows autostart |
| `minimize_to_tray_on_close` | `bool` | `true` | Minimiza quando há instâncias ativas |
| `vram_context_reserve_bytes` | `u64` | `2 GiB` | Mínimo `2 GiB` (aviso, não bloqueia) |
| `vram_tolerance_bytes` | `u64` | `500 MiB` | `0..=vram_context_reserve_bytes` (descontada da reserva) |
| `startup_timeout_secs` | `u32` | `120` | `15..=600` |
| `max_shell_log_bytes` | `u64` | `10 MiB` | Mínimo `1 MiB` |
| `max_rotated_files` | `u8` | `5` | `1..=20` |
| `local_api_enabled` | `bool` | `false` | Opt-in, estritamente loopback `127.0.0.1` |
| `local_api_port` | `u16` | `11440` | `1024..=65535` |

---

### `MemoryEstimate`

| Campo | Tipo | Descrição |
| --- | --- | --- |
| `vram_layers_bytes` | `u64` | Pesos do modelo + draft + mmproj (se GPU) + cache MoE |
| `vram_kv_cache_bytes` | `u64` | KV cache estimado (contexto, slots, K/V types) |
| `vram_overhead_bytes` | `u64` | Margem de runtime CUDA/compute |
| `vram_total_bytes` | `u64` | Soma total estimada na VRAM |
| `ram_weights_bytes` | `u64` | Pesos na RAM (CPU ou experts MoE no Híbrido) |
| `ram_total_bytes` | `u64` | Soma total estimada na RAM |
| `vram_free_bytes` | `Option<u64>` | VRAM livre atual lida via NVML |
| `ram_free_bytes` | `u64` | RAM livre atual do host |
| `effective_vram_reserve_bytes` | `u64` | `reserve − tolerance` |
| `vram_deficit_bytes` | `u64` | `0` se couber; diferença se abaixo da reserva efetiva |
| `ram_deficit_bytes` | `u64` | `0` se couber; diferença se exceder RAM livre |
| `status` | `MemoryEstimateStatus` | `ok`, `vram_low_warning`, `vram_unavailable_warning`, `ram_insufficient` |
| `message` | `Option<string>` | Texto PT-BR explicativo para badge/alerta |

---

### `InstanceState` (extensões v2)

Mantém todos os campos de v1 (`profile_id`, `profile_name`, `processing_mode`, `port`, `status`, `activated_at_utc`, `activated_at_epoch_ms`, `restart_attempt`, `max_restart_attempts`, `last_exit_code`, `last_error`, `pid`, `model_size_bytes`, `vram_snapshot`, `reattached`, `auto_restart_paused`, `telemetry`) e adiciona:
- `role: ProfileRole`
- `slug: string`
- `context_size: u32`
- `memory_warning: Option<string>` (ex.: `"Pouca VRAM · faltam 9,6 GB (aviso)"`)
- `external_port_owner: Option<PortOwnerInfo>`
- `ram_used_bytes: Option<u64>`
- `vram_used_bytes: Option<u64>`

### `PortOwnerInfo`
- `port: u16`
- `pid: u32`
- `process_name: string`
- `is_managed: bool`

### `InstanceMemoryUsage` (em `VramUpdatedPayload`)
- `profile_id: string`
- `profile_name: string`
- `port: u16`
- `pid: Option<u32>`
- `vram_bytes: u64`
- `ram_bytes: u64`

---

## 3. Migração de Schema (`v1` → `v2`)

Executada em `migrate_config_json` (`src-tauri/src/domain/config.rs`) antes de deserializar `PersistedConfig`, preservando `config.json.bak` e gravando via `atomic_write_bytes`:

1. Se `settings.schema_version < 2`:
   - Define `settings.schema_version = 2`.
   - Adiciona defaults: `vram_tolerance_bytes = 500 * 1024 * 1024`, `local_api_enabled = false`, `local_api_port = 11440`, `global_executable_path = ""`.
   - Verifica se todos os perfis v1 compartilham o mesmo `executable_path` não vazio: se sim, promove para `settings.global_executable_path` e limpa `profile.executable_path = null` nos perfis; caso contrário, mantém o caminho individual em cada perfil.
2. Para cada perfil em `profiles`:
   - `role = "principal"`, `start_with_app = false`, `warmup = true`, `mmproj_cpu = false`, `jinja = false`.
   - Gera `slug` único a partir de `name` (fallback `id`).
   - Faz parse de `extra_args`: move flags reconhecidas de `RESERVED_FLAGS` para os campos dedicados (ex.: `--cache-type-k q8_0 --cache-type-v q8_0` → `cache_type_k = "q8_0"`, `cache_type_v = "q8_0"`; `-cmoe`/`--cpu-moe` → `processing_mode = "hybrid"`; `--moe-cache-mib`, `--model-draft`, `-ngld`, `--spec-type`, `--spec-draft-n-max`, `--mmproj`, `--no-mmproj-offload`, `--parallel`, `--fit`, `--no-warmup`, `-b`, `-ub`, `--reasoning-budget`, `--no-reasoning-preserve`, `--temp`, `--top-p`, `--top-k`, `--seed`, `--jinja`, `--load-mode`, `--alias`, `--embedding`, `--pooling`).
   - Flags desconhecidas permanecem intactas em `extra_args`.

---

## 4. Transições de Estado Relevantes

- **Troca de Principal (UI)**: `start_instance(target_id, force_replace_principal = false)` → se outro `principal` estiver ativo/iniciando, retorna `ApiError { code: PRINCIPAL_ALREADY_ACTIVE, details: { active_profile_id, active_profile_name, port } }` → UI abre modal "Trocar para {target}?" → ao confirmar, chama `start_instance(target_id, force_replace_principal = true)` → valida `target` antes de parar o atual → para atual → inicia `target`.
- **Troca de Principal (API local)**: `POST /start/{slug}` chama `start_instance(target_id, force_replace_principal = true)` diretamente.
- **Auto-reassunção na abertura**: órfãos com `profile.start_with_app == true` são reassumidos silenciosamente (`reattached = true`) sem disparar `recovery:orphans-found`; demais órfãos seguem para o modal de remanescentes.
