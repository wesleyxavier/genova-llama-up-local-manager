# Quickstart: Validação do Redesign visual (estética)

**Feature**: `001-redesign-ui-estetica` | **Date**: 2026-11-20

Guia de validação end-to-end. Cada cenário lista o comando e o resultado esperado. Detalhes de
tokens e componentes estão em [contracts/design-tokens.md](./contracts/design-tokens.md) e
[contracts/ui-components.md](./contracts/ui-components.md); entidades em
[data-model.md](./data-model.md).

## Pré-requisitos

- Windows 10/11 x64; Node.js + npm; Rust stable + toolchain Tauri.
- Dependências instaladas no repositório (`C:\Users\User\Documents\TI\Lavi\Web\Genova\src\PROJETOS\LLamaManager`):

```bash
npm install
```

- Para os cenários com o app desktop completo: `llama-server.exe` e um modelo `.gguf` configurados
  em um perfil (o app usa fake server nos testes E2E).

## Gates automatizados (executar antes de qualquer validação manual)

```bash
npm run typecheck        # tsc sem erros
npm run lint             # ESLint sem erros
npm test                 # Vitest (unitários existentes + theme.service)
npm run build            # build Angular de produção
npm run storybook:build  # Smoke-test do catálogo (falha se story quebrar)
cd src-tauri && cargo fmt --check && cargo clippy -- -D warnings && cargo test
```

**Esperado**: todos verdes. `npm run storybook:build` prova que cada componente renderiza nos temas
claro e escuro; axe (addon-a11y) não reporta violação de contraste/ARIA.

## Cenário 1 — Tela Instâncias legível (P1 / SC-001)

```bash
npm run tauri dev
```

1. Com pelo menos 1 perfil parado e 1 ativo, abra a tela **Instâncias**.
2. **Esperado**: cada card mostra nome, status com cor **e rótulo textual**, porta, modelo,
   tempo ativo `HH:MM:SS` atualizando a cada segundo e data/hora de ativação; botão primário
   reflete o estado (`Ativar` parado / `Parar` ativo / desabilitado em `Encerrando`).
3. Perfil com nome/modelo longo: texto truncado/quebrado sem sobrepor controles; nome completo
   acessível (tooltip/`title`).
4. Estado `restarting`: exibe `Reiniciando (tentativa N de 5)`.

## Cenário 2 — Painel de recursos e guarda de VRAM visível (P2)

1. Com VRAM legível: painel exibe usada/total, percentual, livre real, reserva mínima de 2 GB,
   RAM e CPU, com barra proporcional.
2. Simule VRAM indisponível (desligue a GPU/feature): painel mostra erro explícito
   "ativações GPU bloqueadas", **sem valores inventados**.
3. Uso alto: barra em cor de atenção com rótulo textual (não só cor).
4. "Portas em uso" (ex-"Pool de portas") lista as portas das instâncias com nome claro;
   o elemento "Cluster" **não existe** na sidebar (FR-024).

## Cenário 3 — Tema claro/escuro e persistência (P2 / FR-008..FR-010)

1. Alterne o tema pela ação da interface (uma única ação — SC-006).
2. **Esperado**: todas as telas mudam imediatamente, sem reiniciar; componentes equivalentes têm
   a mesma aparência entre telas.
3. Feche e reabra o app: preferência mantida.
4. Escolha "seguir sistema" e alterne o tema do Windows: a interface acompanha.
5. `prefers-reduced-motion` ativo (Windows: desativar animações): transições não funcionais
   desativadas.

## Cenário 4 — Acessibilidade e teclado (P2 / SC-002, SC-003)

1. Apenas com `Tab`/`Shift+Tab`/`Enter`/`Espaço`, execute todas as ações de um card
   (Ativar, Shell, Editar, Copiar URL, Testar) e do cabeçalho (Atualizar, Novo perfil).
2. **Esperado**: ordem de foco segue a ordem visual; anel de foco visível em cada elemento, nos
   dois temas.
3. Leitor de tela (Narrator): mudança de status (`iniciando` → `ativo`) é anunciada.
4. Abra os modais (editar perfil, fechar com instâncias ativas, recuperação de órfãos): foco fica
   preso no modal, `Esc` fecha e o foco retorna ao acionador.

## Cenário 5 — Demais telas e shell (P3 / FR-015)

1. Navegue por **Perfis de ativação**, **Terminal e logs** e **Configurações**.
2. **Esperado**: mesmos componentes/tokens da tela Instâncias; item ativo da sidebar destacado.
3. Terminal e logs: tipografia monoespaçada e níveis INFO/WARN/ERROR destacados, legíveis nos
   dois temas.

## Cenário 6 — Layout e redimensionamento (SC-005)

1. Reduza a janela até a largura mínima; aumente até tela cheia; redimensione verticalmente.
2. **Esperado**: nenhum conteúdo cortado/sobreposto; abaixo do mínimo o conteúdo rola.
3. Feche e reabra: tamanho e posição da janela restaurados (plugin window-state).
4. Verifique o fluxo close-to-tray: fechar com instância ativa minimiza sem perder o estado salvo.

## Cenário 7 — Regressão funcional (SC-004)

```bash
npm run test:e2e   # WebdriverIO + fake llama-server
```

1. **Esperado**: suíte E2E existente passa sem alteração de comportamento (os `data-testid`
   foram preservados).
2. Manualmente: ative/pare/reinicie instância; force erro de porta em uso e VRAM insuficiente;
   confirme mensagens e bloqueios idênticos aos de antes do redesign (FR-019).
3. Ao sair do app, nenhum processo órfão do `llama-server` permanece.

## Critérios de aceite resumidos

| Critério | Verificação |
|----------|-------------|
| SC-001 status em ≤ 3 s | Cenário 1 |
| SC-002 contraste 100% AA | gates (`storybook:build` + axe) + Cenário 4 |
| SC-003 teclado 100% | Cenário 4 |
| SC-004 zero regressões | Cenário 7 + gates |
| SC-005 sem corte/sobreposição | Cenário 6 |
| SC-006 troca de tema em 1 ação | Cenário 3 |
| SC-007 80% preferem novo visual | revisão manual comparativa (antes/depois) |
