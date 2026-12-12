# Implementation Plan: Primeira Release Local v2.0.0 (.msi)

**Branch**: `feature/2.0.0-redesign-multi-perfis` | **Date**: 2026-12-12 | **Spec**: [spec.md](spec.md)

## Summary

Preparar a primeira release **2.0.0** do Llama Server Manager na worktree atual: atualizar versão SemVer para `2.0.0` em todos os manifestos, configurar `bundle.targets` com `"msi"` em `src-tauri/tauri.conf.json`, atualizar documentação (`README.md`, `AGENTS.md`, `docs/2.0.0/RELEASE_NOTES.md`), re-executar todos os quality gates (Rust, Vitest, E2E) e gerar o pacote instalador `.msi` local em `src-tauri/target/release/bundle/msi/`.

## Technical Context

**Language/Version**: Rust (stable) + TypeScript / Angular 22 + Tauri 2 CLI (`@tauri-apps/cli`)
**Primary Dependencies**: Tauri Bundler (WiX `.msi` para Windows x64)
**Target Platform**: Windows 10 / 11 x64
**Testing**: `cargo test`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `npm run typecheck`, `npm run lint`, `npm run test`, `npm run test:e2e`

## Constitution Check (v4.0.0)

| Princípio | Status | Observação |
| --- | --- | --- |
| I–IX (Funcionalidade, Segurança, Offline, UX) | PASS | Release consolida v2.0.0 sem alterar capabilities, sem telemetria e com fontes/assets offline. |
| SemVer & Documentação (`docs/<versão>/`) | PASS | Versão `2.0.0` (MAJOR) e documentação consolidada em `docs/2.0.0/`. |
| Quality Gates | PASS | Todos os testes (Rust, Vitest, E2E) obrigatórios antes do build final do `.msi`. |

## Project Structure

```text
specs/003-release-v2.0.0/
├── spec.md
├── plan.md
├── research.md
├── quickstart.md
├── checklists/requirements.md
└── tasks.md

docs/2.0.0/
├── design/telas-redesign.html
├── prd/redesign-multi-perfis.md
└── RELEASE_NOTES.md
```
