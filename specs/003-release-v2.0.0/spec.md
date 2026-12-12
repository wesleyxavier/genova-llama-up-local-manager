# Feature Specification: Primeira Release Local v2.0.0 (.msi Windows)

**Feature Branch**: `feature/2.0.0-redesign-multi-perfis`

**Created**: 2026-12-12

**Status**: Ready for Planning

**Input**: Preparar a primeira release pública local da versão **2.0.0** do Llama Server Manager na worktree `worktrees/feature/2.0.0-redesign-multi-perfis`, alinhando metadados SemVer (`2.0.0`), documentação (`README.md`, `AGENTS.md`, `CHANGELOG.md` / notas de release) e empacotamento local Windows em formato `.msi`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Alinhar Versão SemVer 2.0.0 e Metadados do Bundle (Priority: P1)

Como mantenedor do aplicativo, quero sincronizar a versão `2.0.0` em todos os manifestos (`package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`) e configurar o empacotamento Windows para gerar instalador `.msi` com metadados consistentes na tela Configurações ("Informações da build").

**Why this priority**: Sem versão unificada em `2.0.0` e target `msi` habilitado, o instalador sai com versão `1.0.0` e sem pacote `.msi`.

**Independent Test**: Conferir versão `2.0.0` nos manifestos e na resposta de `get_build_info`, e confirmar `bundle.targets` incluindo `"msi"` em `src-tauri/tauri.conf.json`.

**Acceptance Scenarios**:

1. **Given** os manifestos na versão `1.0.0`, **When** a atualização de release é aplicada, **Then** `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` e `CHANGELOG.md` exibem `2.0.0`.
2. **Given** a configuração de bundle em `src-tauri/tauri.conf.json`, **When** o build Tauri é executado, **Then** o empacotador gera o instalador `.msi` para Windows x64 (`Llama Server Manager_2.0.0_x64_en-US.msi` ou equivalente configurado).

---

### User Story 2 - Gerar Instalador Local `.msi` com Gates 100% Verdes (Priority: P1)

Como usuário final no Windows, quero instalar e executar a versão `2.0.0` localmente a partir do arquivo `.msi` gerado em `src-tauri/target/release/bundle/msi/`, com todos os testes automatizados (Rust, Vitest, E2E) e documentação (`README.md`, `AGENTS.md`) atualizados antes da publicação.

**Why this priority**: Garante que a primeira publicação local seja reproduzível, offline, assinada/empacotada corretamente pelo WiX Toolset do Tauri e validada por todos os testes.

**Independent Test**: Executar `cargo test`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `npm run typecheck`, `npm run lint`, `npm run test`, `npm run test:e2e` e `npm run tauri build -- --bundles msi`, verificando existência e tamanho válido (> 0 bytes) do `.msi` gerado.

**Acceptance Scenarios**:

1. **Given** toda a suíte de testes e quality gates executada na sessão atual, **When** `npm run tauri build -- --bundles msi` é concluído, **Then** o arquivo `.msi` da versão `2.0.0` existe em `src-tauri/target/release/bundle/msi/` sem erros de build ou assets faltantes.
2. **Given** a documentação do projeto, **When** a release é finalizada, **Then** `README.md`, `AGENTS.md` e `docs/2.0.0/RELEASE_NOTES.md` descrevem a v2.0.0 e os comandos de build/publicação local.

---

### Edge Cases

- **Ferramenta WiX ausente ou cache de bundle**: o Tauri 2 usa WiX Toolset para `.msi`; caso falhe o download/localização do WiX, reportar erro claramente sem alterar `capabilities/default.json` nem contornar regras de segurança.
- **Identificador terminando em `.app`**: `tauri.conf.json` usa `com.llamaservermanager.app` (warning conhecido apenas para macOS; no Windows x64 não bloqueia geração de `.msi`).
- **Workspace / Git**: artefatos pesados em `src-tauri/target/` e `dist/` continuam ignorados pelo `.gitignore`; nenhum commit/push ocorre sem autorização explícita.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Atualizar a versão SemVer para `2.0.0` em `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` e `src-tauri/tauri.conf.json`.
- **FR-002**: Configurar `bundle.targets` em `src-tauri/tauri.conf.json` incluindo `"msi"` (Windows x64) e validar `frontendDist` apontando para o diretório real de build do Angular.
- **FR-003**: Atualizar `README.md`, `AGENTS.md` (removendo pendências resolvidas #1 e #5 e corrigindo caminhos) e criar `docs/2.0.0/RELEASE_NOTES.md` documentando as novidades da v2.0.0 e instruções de geração local do `.msi`.
- **FR-004**: Executar todos os quality gates obrigatórios da Constitution v4.0.0 (`cargo test`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `npm run typecheck`, `npm run lint`, `npm run test`, `npm run test:e2e`) com 100% de aprovação após o bump de versão.
- **FR-005**: Executar o build de produção local (`npm run tauri build -- --bundles msi`) e confirmar a criação do instalador `.msi` em `src-tauri/target/release/bundle/msi/`.

### Key Entities

- **ReleaseBundle**: Artefato `.msi` gerado pelo Tauri Bundler para Windows x64 contendo o binário `llama-server-manager.exe` v2.0.0 e o frontend Angular 22 compilado (100% offline, fontes e ícones locais).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Todos os manifestos (`package.json`, `Cargo.toml`, `tauri.conf.json`) reportam exatamente `"2.0.0"`.
- **SC-002**: 100% dos testes unitários Rust, integração Rust, Vitest, lint, typecheck e E2E desktop passam após a atualização de versão.
- **SC-003**: O instalador `.msi` da versão `2.0.0` é gerado localmente com sucesso em `src-tauri/target/release/bundle/msi/` sem dependências externas em runtime.
