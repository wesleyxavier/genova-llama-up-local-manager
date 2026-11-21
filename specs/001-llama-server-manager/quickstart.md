# Quickstart & Validation Guide: Llama Server Manager

**Date**: 2026-11-18  
**Branch**: `001-llama-server-manager`  
**Spec**: [spec.md](./spec.md) | **Plan**: [plan.md](./plan.md)

## 1. Pré-requisitos do Ambiente (Windows 10/11 x64)

- **Rust**: toolchain `stable` (`rustc 1.100.0+`, `cargo`, `rustfmt`, `clippy`)
- **Node.js**: `^22.22.0 || ^24.15.0 || >= 26.0.0` (exigido pelo Angular 22; atualizar se o host estiver em `v22.20.0`) e `npm`
- **Angular CLI**: `22.x` (`@angular/cli`) + **Vitest** (padrão do `ng test` no Angular 22)
- **WebView2**: Microsoft Edge WebView2 Runtime (nativo no Windows 11; instalado no Windows 10)
- **Para validação manual com GPU real**:
  - GPU dedicada NVIDIA (ex.: RTX 3060 12 GB) com driver atualizado (`nvml.dll` disponível)
  - Binário `llama-server.exe` (llama.cpp) e ao menos dois modelos `.gguf` locais (ex.: um leve < 4 GB e um grande > 9,5 GB para validar a guarda de VRAM)

## 2. Gates Automatizados (CI / Local)

Após implementar o projeto, execute na raiz do repositório:

```powershell
# 1. Backend Rust: testes unitários + integração (inclui fake llama-server), formatação e lint
cargo test --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings

# 2. Frontend Angular 22 / TypeScript: verificação de tipos, lint, unitários (Vitest) e build
npx tsc --noEmit
npm run lint
npm run test -- --watch=false
npm run build

# 3. E2E Desktop real (Windows WebView2 + WebdriverIO + fake_llama_server)
npm run tauri build -- --debug --no-bundle
npm run test:e2e
```

## 3. Cenários de Validação Ponta a Ponta

### Cenário A — Perfil Padrão, Saúde `/health` e Relógio `HH:MM:SS` (US1)
1. Inicie em modo desenvolvimento: `npm run tauri dev`.
2. Selecione `llama-server.exe` e um `.gguf` válido no perfil padrão.
3. Verifique a pré-visualização da linha de comando (`-m ... -c 4096 -ngl 999 --host 127.0.0.1 --port 8080`).
4. Clique em **Ativar**.
5. **Esperado**: status muda para `iniciando`, só passa para `ativo` após `GET http://127.0.0.1:8080/health` retornar `{"status":"ok"}`, exibe data/hora de ativação e o relógio `HH:MM:SS` avança sem deriva.
6. Clique em **Parar**.
7. **Esperado**: status volta para `parado` e `Get-Process llama-server -ErrorAction SilentlyContinue` retorna vazio.

### Cenário B — Tela "Shell" e Alerta de Estouro de Contexto (US2)
1. Com instância ativa (`-c 512`), abra sua tela **Shell**.
2. Envie uma requisição local para `http://127.0.0.1:8080/v1/chat/completions` com prompt acima de 512 tokens.
3. **Esperado**: linha de erro aparece na tela **Shell** em ≤ 1 s destacada como `ContextLimitExceeded` e um alerta visível aparece com o nome da instância, horário e orientação para aumentar `-c`.
4. Teste busca, filtro por `erros`, **Copiar** e **Exportar**.

### Cenário C — Recuperação Automática (5 Tentativas) (US3)
1. Com instância ativa, finalize o processo externamente (`Stop-Process -Name llama-server -Force`).
2. **Esperado**: o app registra o código de saída na tela **Shell** e entra em `reiniciando (tentativa 1 de 5)`, voltando para `ativo` quando `/health` responder e zerando o contador.
3. Aponte um modelo corrompido (ou force falha em todas as tentativas) e ative.
4. **Esperado**: após 5 tentativas falhas, o status passa para `erro` e o usuário é avisado (inclusive por notificação do Windows se a janela estiver oculta).

### Cenário D — Guarda de VRAM (Reserva Mínima de 2 GB) e Modo Somente CPU (US4, US5)
1. Na RTX 3060 12 GB (~1 GB usado por monitores → ~11 GB livres):
   - Tente ativar perfil `GPU` com modelo de ~9,5 GB → **Esperado**: bloqueio com memória necessária, livre e reserva mínima de 2 GB.
   - Ative perfil `GPU` com modelo de ~8 GB → **Esperado**: ativação permitida (~3 GB livres > 2 GB).
   - Tente ativar um segundo perfil com configuração idêntica mudando só a porta → **Esperado**: bloqueio (`DUPLICATE_ACTIVE_CONFIG`).
   - Ative um perfil especial **Somente CPU** (`-ngl 0`) em outra porta → **Esperado**: ativa sem acionar a guarda de VRAM.

### Cenário E — Bandeja, Sair Sem Órfãos e Recuperação Pós-Crash (US6)
1. Com instância ativa, feche a janela principal → **Esperado**: app permanece na bandeja.
2. Pelo menu da bandeja, clique em **Sair** → **Esperado**: todas as instâncias são encerradas antes do fechamento (zero processos `llama-server.exe` restantes).
3. Inicie uma instância, finalize o processo do app (`Stop-Process`) de forma abrupta e reabra o app → **Esperado**: modal de recuperação detecta a instância viva e oferece **Encerrar** ou **Reassumir controle**.
