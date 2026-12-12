# Research: Empacotamento .msi e Release v2.0.0

1. **Tauri Windows Bundler (`.msi`)**:
   - Em `src-tauri/tauri.conf.json`, `bundle.targets` estava como `["nsis"]`. Alterar para `["msi"]` (ou `["msi", "nsis"]`) habilita o instalador Windows Installer (`.msi`) via WiX em `src-tauri/target/release/bundle/msi/`.
   - O comando `npm run tauri build -- --bundles msi` gera exclusivamente o `.msi` sem exigir assinatura digital externa para publicação local.
2. **Sincronização de Versão (`2.0.0`)**:
   - `get_build_info` em `src-tauri/src/app/commands.rs` lê `env!("CARGO_PKG_VERSION")`, portanto atualizar `src-tauri/Cargo.toml` atualiza automaticamente o campo "Versão do app" exibido em Configurações.
   - `package.json` e `src-tauri/tauri.conf.json` devem estar igualmente em `"2.0.0"` para consistência do installer MSI (`ProductVersion`).
3. **Atualização de Documentação e Memória**:
   - `README.md` e `AGENTS.md` precisam refletir v2.0.0, remover pendências #1 e #5 já resolvidas e documentar o comando de geração do `.msi`.
