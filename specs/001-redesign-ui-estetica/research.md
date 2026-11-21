# Research: Redesign visual da interface (estética)

**Feature**: `001-redesign-ui-estetica` | **Date**: 2026-11-20

Este documento consolida as decisões técnicas da Phase 0 para o redesign. Todas as escolhas
respeitam a Constituição v2.2.0 (em especial os Princípios V — local-first, VII — execução
segura e VIII — design system) e o estado atual do repositório.

---

## R1 — Biblioteca de componentes base: Angular Material 22 + CDK

**Decision**: Instalar `@angular/material@22` e `@angular/cdk@22` e usá-los como base dos
componentes interativos (botões, diálogos, campos de formulário, tooltip, slide-toggle, select),
com tema M3 **customizado** via CSS custom properties `--mat-sys-*` mapeadas dos tokens próprios
do app (`--lsm-*`).

**Rationale**:
- O Princípio VIII exige explicitamente Angular Material + CDK como design system base com tema
  customizado (não o tema padrão). Hoje o pacote **não está instalado** — é o principal gap.
- O CDK entrega primitivas de acessibilidade prontas (`FocusTrap`, `cdkTrapFocus`,
  `LiveAnnouncer`, `Overlay`) que aceleram FR-012/FR-013 (teclado, foco e anúncios).
- Definir os tokens `--mat-sys-*` em CSS puro funciona porque os componentes M3 consomem essas
  variáveis; evita introduzir SCSS no projeto.

**Alternatives considered**:
- *Continuar 100% custom (sem Material)*: viola o Princípio VIII.
- *Introduzir SCSS apenas para usar o mixin `mat.theme()`*: Tailwind 4 não é projetado para
  preprocessadores (pipeline PostCSS/Lightning CSS atual); overrides em CSS puro atingem o mesmo
  resultado com menos risco.
- *Angular Material com tema padrão*: rejeitado pela constituição (identidade visual própria).

---

## R2 — Catálogo de componentes: Storybook 10 com `@storybook/angular-vite`

**Decision**: Instalar **Storybook 10.x** com o framework **`@storybook/angular-vite`** (recomendado
pela documentação oficial para Angular ≥ 21), addons `@storybook/addon-a11y` e
`@storybook/addon-vitest`. Stories co-localizadas (`*.stories.ts`) com smoke-test por componente
nos temas claro e escuro.

**Rationale**:
- A documentação oficial do Storybook (v10.6) indica `@storybook/angular-vite` para Angular ≥ 21
  com builds mais rápidos e integração Vitest; o range suportado cobre Angular 22.
- O gate de merge da Constituição exige "Storybook com pelo menos um smoke-test de cada componente
  e verificação visual manual nos temas claro e escuro".
- O addon `a11y` roda axe sobre cada story, atendendo SC-002 (contraste/auditoria automatizada).

**Alternatives considered**:
- *`@storybook/angular` (webpack)*: funciona (Angular ≥ 18 < 23), porém mais lento e sem integração
  Vitest nativa; o projeto já usa o builder Vite do Angular 22.
- *Sem Storybook*: viola o gate da constituição.

**Riscos e mitigação**: compatibilidade fina entre addon-vitest e Angular 22 (signals/zoneless)
deve ser validada na task de fundação; fallback documentado — executar smoke-tests via render
direto no Vitest existente, mantendo as stories como catálogo.

---

## R3 — Tema claro/escuro: tokens em CSS + `ThemeService` com localStorage

**Decision**: Tokens em CSS custom properties sob `:root[data-theme="light"]` e
`:root[data-theme="dark"]` (dark como padrão inicial, conforme referência visual). `ThemeService`
(Standalone, Signals) resolve `light | dark | system`, persiste em `localStorage`
(`lsm.theme`) e escuta `matchMedia('(prefers-color-scheme: dark)')` para o modo "seguir sistema".

**Rationale**:
- FR-008/FR-009 e Edge Case "mudança de tema do SO" exigem alternância sem reinício e persistência.
- `localStorage` é local, síncrono e suficiente para preferência de apresentação; não requer
  migração de schema do `AppSettings` no backend (evita mudança desnecessária — YAGNI/Princípio VII).
- Material M3 consome `color-scheme`; aplicar `data-theme` no `<html>` também ajusta controles
  nativos e scrollbars.

**Alternatives considered**:
- *Persistir no `AppSettings` (backend)*: exigiria novo campo + migração de schema para uma
  preferência puramente visual; custo desproporcional.
- *`@tauri-apps/plugin-store`*: dependência extra sem ganho sobre `localStorage` para este caso.

---

## R4 — Ícones: Material Icons bundlados localmente (offline)

**Decision**: Usar o conjunto **Material Icons** empacotado via npm
(`@material-design-icons/font`, woff2 + CSS locais) com um componente wrapper `app-icon`
(`<span class="material-icons">nome</span>` + `aria-hidden`/label). Conjunto fechado de até
12 ícones.

**Rationale**:
- FR-016 e Princípio VIII exigem um único conjunto consistente (Material Icons).
- Princípio V (100% offline) proíbe CDN do Google Fonts; o pacote npm entrega os arquivos e o
  build os inclui em `public/`/bundle.

**Alternatives considered**:
- *CDN Google Fonts*: viola local-first/offline.
- *SVGs inline soltos*: sem unicidade garantida e mais código manual; Material Icons já é o padrão
  exigido pela constituição.

---

## R5 — Persistência de tamanho/posição da janela: `tauri-plugin-window-state` v2

**Decision**: Adicionar o plugin oficial `tauri-plugin-window-state` (v2): registrar em
`src-tauri/src/lib.rs` (`.plugin(tauri_plugin_window_state::Builder::default().build())`), habilitar
`window-state:default` em `src-tauri/capabilities/default.json` e validar o comportamento de
restauração após fechar/reabrir (incluindo o fluxo close-to-tray).

**Rationale**:
- Princípio VIII exige persistir tamanho e posição da janela entre sessões; hoje **não há** essa
  persistência no backend.
- Plugin oficial, manutenção pela Tauri, sem lógica de domínio própria (não aciona TDD de domínio;
  gates `cargo test/clippy/fmt` continuam obrigatórios).

**Alternatives considered**:
- *Implementação manual em `AppSettings`*: mais código, mais testes, mesmo resultado; rejeitado por
  YAGNI.

**Nota operacional**: com close-to-tray (`api.prevent_close()` + `hide()`), o estado deve ser
salvo também nesse caminho (chamar `save_window_state` no handler de `CloseRequested` ou confiar no
auto-save do plugin ao esconder — validar no quickstart).

---

## R6 — Modais: migrar para `MatDialog` preservando comportamento

**Decision**: Migrar `profile-editor-modal`, `orphan-recovery-modal` e `close-confirm-modal` para
`MatDialog` (com `data`/`afterClosed` tipados), mantendo textos, fluxos e `data-testid`
observáveis pelo E2E.

**Rationale**:
- FR-012/FR-013 exigem foco preso no modal, retorno de foco e rotulagem acessível; `MatDialog`
  entrega focus trap, `aria-modal`, Esc configurável e restauração de foco.
- Reduz código próprio de overlay e garante consistência visual única.

**Alternatives considered**:
- *Manter modais custom e adicionar focus trap manual com CDK*: mais código e risco de regressão
  de acessibilidade; MatDialog já é a base exigida.

---

## R7 — Coexistência Tailwind 4 + Angular Material

**Decision**: Manter `@import 'tailwindcss'` em `src/styles.css` e configurar o preflight para não
sobrescrever estilos do Material (Tailwind com `@layer` + reset controlado), usando Tailwind para
layout/utilitários e tokens para cores/tipografia. Classes de cor arbitrárias (`bg-[#...]`) são
substituídas por classes token-based (`bg-surface`, `text-on-surface`, `border-outline`).

**Rationale**:
- O projeto já usa Tailwind 4 com `@theme`; remover seria regressão de produtividade e reescrita
  desnecessária.
- Centralizar cores em tokens elimina as cores hardcoded espalhadas pelos 11 componentes e garante
  a paridade claro/escuro (FR-008/FR-010).

**Alternatives considered**:
- *Remover Tailwind e usar só Material*: reescrever todo o layout sem ganho; rejeitado.
- *Manter cores hardcoded*: impossibilita tema claro consistente.

---

## R8 — Acessibilidade e contraste: auditoria automatizada + revisão manual

**Decision**: `@storybook/addon-a11y` (axe) rodando em cada story nos dois temas como verificação
automatizada, complementado por checklist manual de contraste (ferramenta de picker) e navegação
por teclado. Metas: 4,5:1 (texto normal), 3:1 (texto grande/não textual), foco visível, ordem de
tab lógica e `aria-live` para mudanças de status (`LiveAnnouncer` do CDK).

**Rationale**: SC-002/SC-003 e FR-011..FR-013; axe captura a maior parte das violações de
contraste/ARIA, e a revisão manual cobre o que a automação não vê (foco, ordem, contexto).

**Alternatives considered**: apenas auditoria manual (não escala, propensa a erro) ou apenas axe
(não cobre foco/teclado).

---

## R9 — Movimento reduzido e micro-interações

**Decision**: Transições apenas funcionais (mudança de status, carregamento, hover/foco) com
durações curtas em tokens (`--lsm-duration-*`); `@media (prefers-reduced-motion: reduce)` zera
durações/animações não essenciais.

**Rationale**: FR-017 e Edge Case de redução de movimento.

**Alternatives considered**: animações decorativas — proibidas pelo Princípio VIII.

---

## R10 — Estratégia de migração incremental sem regressão

**Decision**: Ordem de implementação: (A) fundação — Material/CDK, tokens, ThemeService,
Storybook, ícones/fonts locais; (B) primitivos `src/app/ui/*` com stories e testes; (C) titlebar +
sidebar; (D) tela Instâncias (cards + painel de recursos + portas em uso); (E) demais telas e
modais; (F) acessibilidade/contraste/motion, `window-state`, README, `graphify update`, validação
E2E completa. Cada etapa encerra com gates verdes (`typecheck`, `lint`, `test`, `storybook:build`).

**Rationale**: mantém o app utilizável em cada etapa, preserva `data-testid` e permite reverter
uma etapa isoladamente.

**Alternatives considered**: big-bang rewrite — alto risco de regressão funcional (SC-004).

---

## R11 — Fontes: stack de sistema (offline)

**Decision**: Manter a stack de fontes do sistema (`Inter`/`Segoe UI` para sans e
`JetBrains Mono`/`Cascadia Code`/`Consolas` para mono), expostas pelos tokens
`--lsm-font-sans`/`--lsm-font-mono`.

**Rationale**: zero download (Princípio V), legibilidade adequada no Windows 10/11; trocar por
bundling de woff2 fica como evolução possível sem alterar o contrato de tokens.

**Alternatives considered**: bundlar Inter/JetBrains Mono — peso extra no repositório sem ganho
visual decisivo nesta fase.
