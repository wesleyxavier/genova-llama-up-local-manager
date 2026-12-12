# Contrato da API HTTP Local (Loopback) — v2.0.0

**Binding obrigatório**: estritamente `127.0.0.1:{local_api_port}` (padrão `11440`, configurável em Configurações; desabilitada por padrão — opt-in). Nunca escutar em `0.0.0.0` ou interfaces externas.

**Content-Type**: `application/json; charset=utf-8`.

---

## 1. Resolução do parâmetro `{slug}`

O identificador `{slug}` nas rotas aceita, nesta ordem de precedência:
1. Match exato de `profile.slug` (case-insensitive, ex.: `julia-1-bf16`, `gemma-4-mtp-visao`);
2. Match exato de `profile.id`;
3. Match exato do alias especial `"principal"` (apenas em `GET /status/{slug}`: refere-se ao perfil `Principal` ativo ou `"parado"` se nenhum Principal estiver ativo);
4. Match único por prefixo de `profile.slug` (ex.: `julia` casa com `julia-1-bf16` e `gemma` casa com `gemma-4-mtp-visao` se houver exatamente 1 correspondência). Se houver ambiguidade (2+ matches), retorna HTTP `409 Conflict`.

---

## 2. Endpoints

### `GET /status`
Consulta o estado resumido e detalhado de todos os perfis.

**Response `200 OK`**:
```json
{
  "principal": "parado",
  "active_principal": null,
  "profiles": [
    {
      "id": "uuid-julia",
      "slug": "julia-1-bf16",
      "name": "Julia-1 BF16",
      "role": "auxiliary",
      "status": "active",
      "status_pt": "ativo",
      "port": 11436,
      "pid": 8421
    }
  ]
}
```

### `GET /status/{slug}`
Consulta rápida de um perfil específico (e resumo do Principal, conforme exemplo da tela de Configurações).

**Response `200 OK`** (ex.: `GET /status/julia`):
```json
{
  "julia": "ativo",
  "principal": "parado",
  "profile": {
    "id": "uuid-julia",
    "slug": "julia-1-bf16",
    "name": "Julia-1 BF16",
    "role": "auxiliary",
    "status": "active",
    "port": 11436,
    "pid": 8421
  }
}
```

**Errors**: `404 Not Found` (`PROFILE_NOT_FOUND`), `409 Conflict` (`AMBIGUOUS_SLUG`).

### `POST /start/{slug}`
Ativa o perfil solicitado. Se o perfil for `principal` e outro `principal` estiver ativo, **realiza a troca direta sem modal**: valida o novo perfil primeiro, para o anterior e inicia o novo.

**Response `200 OK`**:
```json
{
  "ok": true,
  "started_profile": {
    "id": "uuid-gemma",
    "slug": "gemma-4-mtp",
    "name": "Gemma 4 + MTP + visão",
    "port": 11435,
    "status": "starting"
  },
  "stopped_profile": {
    "id": "uuid-qwen",
    "slug": "qwen-3-6-35b-hibrido",
    "name": "Qwen 3.6 35B híbrido",
    "port": 11435
  }
}
```

**Errors**:
- `404 Not Found`: perfil não encontrado.
- `409 Conflict`: porta ocupada por processo externo (`PORT_IN_USE_EXTERNAL`), configuração duplicada (`DUPLICATE_ACTIVE_CONFIG`), ou slug ambíguo.
- `422 Unprocessable Entity`: arquivo ausente (`FILE_NOT_FOUND`), RAM insuficiente (`RAM_INSUFFICIENT`) ou erro de validação (`VALIDATION_ERROR`).
- `500 Internal Server Error`: falha de spawn (`PROCESS_SPAWN_FAILED`).

### `POST /stop/{slug}`
Para o perfil solicitado se estiver ativo/iniciando/reiniciando. Idempotente se já parado.

**Response `200 OK`**:
```json
{
  "ok": true,
  "profile": {
    "id": "uuid-gemma",
    "slug": "gemma-4-mtp",
    "name": "Gemma 4 + MTP + visão",
    "status": "stopped"
  },
  "already_stopped": false
}
```

**Errors**: `404 Not Found` (`PROFILE_NOT_FOUND`), `409 Conflict` (`AMBIGUOUS_SLUG`).
