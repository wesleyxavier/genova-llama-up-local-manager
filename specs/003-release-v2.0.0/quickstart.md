# Quickstart: Build e Validação do Instalador Local v2.0.0 (.msi)

```powershell
cd worktrees/feature/2.0.0-redesign-multi-perfis

# 1. Quality gates completos
cargo test --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
npm run typecheck
npm run lint
npm run test
npm run test:e2e

# 2. Gerar instalador .msi local
npm run tauri build -- --bundles msi

# 3. Conferir artefato gerado
Get-ChildItem src-tauri/target/release/bundle/msi/*.msi
```
