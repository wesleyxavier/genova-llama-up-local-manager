# Tasks: Primeira Release Local v2.0.0 (.msi Windows)

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [quickstart.md](quickstart.md)
**Execution Policy**:
- Toda execução de implementação e build será delegada ao subagente `@agent-minimal-executor` (`C:\Users\User\.agents\agents\agent-minimal-executor.md`), com re-execução/verificação dos testes na sessão principal.
- Nenhum `git commit`, `git push` ou criação de PR sem autorização explícita do usuário.

---

## 0. Branch

- [x] T000 Utilizar a worktree existente `worktrees/feature/2.0.0-redesign-multi-perfis` (branch `feature/2.0.0-redesign-multi-perfis` baseada em `develop`) com `specs/003-release-v2.0.0/` criada.

---

## Phase 1: Bump de Versão e Configuração do Bundle `.msi`

- [x] T001 Atualizar `"version": "2.0.0"` em `package.json`, `package-lock.json`, `src-tauri/Cargo.toml` e `src-tauri/tauri.conf.json`, e configurar `bundle.targets` para `["msi", "nsis"]` (ou `["msi"]`) em `src-tauri/tauri.conf.json`.
- [x] T002 Atualizar `src-tauri/Cargo.lock` executando `cargo check --manifest-path src-tauri/Cargo.toml` e verificar se `src-tauri/src/app/commands.rs` (`get_build_info`) e `e2e/` refletem `2.0.0` sem regressões.

---

## Phase 2: Documentação de Release e Pré-PR

- [x] T003 [P] Criar `docs/2.0.0/RELEASE_NOTES.md` consolidando as mudanças da v2.0.0 (multi-perfis, Híbrido MoE, estimativa VRAM/RAM, tema claro único, Logs virtualizados, API local loopback, bandeja sincronizada).
- [x] T004 [P] Atualizar `README.md` (corrigindo caminho antigo `src/PROJETOS/DESIGN/`, documentando v2.0.0, API local, Storybook, estrutura `docs/2.0.0/` e comando `npm run tauri build -- --bundles msi`).
- [x] T005 [P] Atualizar `AGENTS.md` removendo pendências #1 (bandeja sincronizada) e #5 (`vram_blocked`) resolvidas e registrando `specs/003-release-v2.0.0/`.
- [x] T006 Registrar resumo/decisões da release v2.0.0 no `MemoryGraph` (`project:llama-server-manager`).

---

## Phase 3: Verificação Completa e Publicação Local (`.msi`)

- [x] T007 Executar bateria completa de testes na sessão atual pós-bump: `cargo test --manifest-path src-tauri/Cargo.toml`, `cargo fmt --manifest-path src-tauri/Cargo.toml --check`, `cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings`, `npm run typecheck`, `npm run lint`, `npm run test` e `npm run test:e2e`.
- [x] T008 Executar `npm run tauri build -- --bundles msi` via `@agent-minimal-executor` e validar o arquivo `.msi` gerado em `src-tauri/target/release/bundle/msi/`.

---

## Phase 4: Encerramento Git (Somente após autorização explícita)

- [ ] T009 Solicitar autorização explícita do usuário para `git commit`, `git push` e PR (se desejado).
