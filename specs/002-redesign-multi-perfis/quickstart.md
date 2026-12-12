# Quickstart & Validação End-to-End: Redesign Visual e Multi-Perfis v2.0.0

**Worktree**: `worktrees/feature/2.0.0-redesign-multi-perfis`
**Referências**: [spec.md](spec.md) | [data-model.md](data-model.md) | [contracts/tauri-ipc.md](contracts/tauri-ipc.md) | [contracts/local-api.md](contracts/local-api.md) | [contracts/design-tokens.md](contracts/design-tokens.md)

---

## 1. Pré-requisitos e Setup

```powershell
cd worktrees/feature/2.0.0-redesign-multi-perfis
npm install
```

## 2. Verificações Automatizadas (Quality Gates)

```powershell
# Backend Rust (TDD + formatação + lint)
cargo test --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings

# Frontend Angular + Vitest + Storybook
npm run typecheck
npm run lint
npm run test
npm run test:stories

# E2E Desktop (APPDATA isolado)
npm run test:e2e
```

## 3. Cenários de Validação Manual / Funcional

### Cenário A — Migração v1 → v2 e Perfis de Referência (US1)
1. Copiar um `config.json` v1 contendo `--cache-type-k q8_0 --cache-type-v q8_0` em `extra_args` para um `%APPDATA%\LlamaServerManager` isolado.
2. Abrir o app (`npm run tauri dev`) e verificar que `config.json.bak` foi criado e `schema_version` subiu para `2` com `cache_type_k` e `cache_type_v` preenchidos.
3. Criar os 4 perfis de referência (Gemma 4 12B MTP na 11435, Qwen 3.6 35B Híbrido na 11435, Julia-1 BF16 Auxiliar na 11436 com `Iniciar com o app`, Embedding v5-nano na 11437 em CPU) e conferir no preview que 100% das flags batem sem texto livre em `extra_args`.

### Cenário B — VRAM Não-Bloqueante, Porta Externa e Troca de Principal (US2)
1. Com Julia ativa ocupando VRAM, verificar na tela Instâncias que Gemma e Qwen exibem badge âmbar `Pouca VRAM · faltam X GB (aviso)` mantendo o botão `Ativar` clicável.
2. Subir um `fake_llama_server` externo na porta `11435` e verificar que a linha mostra `Porta 11435 em uso por outro processo` com PID e nome, bloqueando `Ativar`.
3. Com Qwen ativo, clicar em `Ativar` no Gemma e confirmar o modal `Trocar para Gemma 4 + MTP?` → `Parar e ativar`, verificando que Julia e Embedding permanecem intactos.

### Cenário C — Visual Tema Claro, Responsividade e Bandeja (US3)
1. Abrir `npm run storybook` e inspecionar todas as primitivas e 6 telas contra `docs/2.0.0/design/telas-redesign.html`.
2. Redimensionar a janela abaixo de `720 px` e confirmar colapso do menu superior sem cortes.
3. Ativar/parar uma instância e confirmar atualização automática do menu e tooltip da bandeja exibindo `VRAM` e `RAM` em linhas separadas.

### Cenário D — Logs sob Rajada e Classificação W/E (US4)
1. Subir instância fake emitindo > 500 linhas/s com prefixos `I`, `W`, `E` e `CONTEXT_LIMIT_EXCEEDED`.
2. Confirmar que a UI não congela, `W` aparece em âmbar (nunca vermelho), rolar para cima exibe `Pausado ao rolar · N linhas novas` e `Voltar ao vivo` retoma o fim.

### Cenário E — API Local Loopback (US5)
1. Habilitar `Ativar a API local` (porta `11440`) em Configurações e clicar em `Salvar alterações`.
2. Executar:
   ```powershell
   Invoke-RestMethod http://127.0.0.1:11440/status
   Invoke-RestMethod http://127.0.0.1:11440/status/julia
   Invoke-RestMethod -Method Post http://127.0.0.1:11440/start/gemma
   Invoke-RestMethod -Method Post http://127.0.0.1:11440/stop/gemma
   ```
3. Confirmar troca direta de Principal sem modal e encerramento limpo ao desativar a API local.
