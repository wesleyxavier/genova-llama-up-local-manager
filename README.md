# llama-server-manager (v2.0.0)

Gerenciador de servidor local **llama.cpp** — interface desktop (Angular + Tauri) com tema claro único para criar, configurar, iniciar, parar e monitorar instâncias de modelos LLM rodando localmente.

## O que é

Uma aplicação desktop que envolve servidores `llama-server` (llama.cpp), permitindo operar múltiplos perfis simultâneos com papéis dedicados (`Principal`, `Auxiliar` e `Embedding`), cada um com seu próprio modelo, porta, configuração de GPU/CPU, parâmetros de contexto e persistência de histórico/conversa.

### Recursos da v2.0.0

- **Multi-perfis por papel**: organização e execução de instâncias nos papéis `Principal`, `Auxiliar` e `Embedding`.
- **Modo `Híbrido MoE`**: suporte a execução híbrida para modelos Mixture-of-Experts, além dos modos dedicados de GPU e Somente CPU.
- **Tema claro único**: interface visual redesenhada em tema claro consistente com Angular Material e Tailwind CSS.
- **API local opt-in**: servidor HTTP local opcional em `127.0.0.1:11440` (desabilitado por padrão, ativado explicitamente pelo usuário).

## Stack

| Camada | Tecnologia | Versão |
| ------ | ---------- | ------ |
| Frontend | Angular + Angular Material/CDK | 22 |
| Build / Empacotamento | Tauri | 2 |
| Linguagem | TypeScript | ~6.0 |
| Estilização | Tailwind CSS | 4 |
| Catálogo de UI | Storybook | 10 |
| Testes unitários | Vitest | 5 |
| E2E | WebdriverIO + Tauri service | 9 |
| Lint | ESLint (flat config) | 9 |

## Estrutura da pasta

```text
src/PROJETOS/LLamaManager/
├── .agents/          # Skills e regras locais de IA (speckit, etc.)
├── .angular/         # Cache do Angular CLI
├── .github/          # CI / workflows
├── .specify/         # Especificações Speckit
├── .storybook/       # Configuração do Storybook
├── dist/             # Build de saída (ignorado pelo git)
├── docs/             # Documentação do projeto
│   └── 2.0.0/
│       ├── design/           # Protótipos e referências visuais
│       ├── prd/              # PRDs da v2.0.0
│       └── RELEASE_NOTES.md  # Notas de lançamento da v2.0.0
├── e2e/              # Testes E2E (WebdriverIO)
├── node_modules/     # Dependências (ignorado pelo git)
├── public/           # Assets estáticos
├── specs/            # Specs do projeto
├── src-tauri/        # Código Rust do Tauri (backend desktop)
├── src/              # Código-fonte Angular
│   ├── app/
│   │   ├── components/   # Componentes de UI
│   │   ├── services/     # Serviços (tauri-client, instances.store, uptime-clock)
│   │   ├── tests/        # Testes unitários
│   │   └── types/        # Tipos compartilhados (ipc, etc.)
│   ├── index.html
│   ├── main.ts
│   └── styles.css
├── .editorconfig
├── .gitignore
├── .graphifyignore
├── .postcssrc.json
├── .prettierrc
├── angular.json
├── eslint.config.mjs
├── package.json
├── package-lock.json
├── tsconfig.app.json
├── tsconfig.json
├── tsconfig.spec.json
├── vitest.storybook.config.mts
└── README.md         # Este arquivo
```

## Scripts disponíveis

| Script | Descrição |
| ------ | --------- |
| `npm start` | Inicia o servidor de desenvolvimento Angular (`ng serve`) |
| `npm run build` | Gera build de produção Angular (`ng build`) |
| `npm run watch` | Build em modo watch (desenvolvimento) |
| `npm run test` | Roda testes unitários (Vitest via Angular) |
| `npm run test:stories` | Roda testes de stories (Vitest + Storybook) |
| `npm run storybook` | Inicia o servidor Storybook na porta 6006 |
| `npm run storybook:build` | Gera build estático do Storybook (`storybook-static/`) |
| `npm run typecheck` | Verificação de tipos TypeScript (`tsc --noEmit`) |
| `npm run lint` | Lint do código-fonte e E2E (ESLint) |
| `npm run tauri` | CLI do Tauri |
| `npm run test:e2e` | Build debug + cargo build + testes E2E (WebdriverIO) |

## Como rodar

```bash
# Instalar dependências
npm install

# Rodar em desenvolvimento (apenas frontend Angular)
npm start

# Rodar Storybook em desenvolvimento
npm run storybook

# Build de produção do frontend
npm run build

# Rodar app desktop completo (Tauri)
npm run tauri dev

# Build do app desktop para distribuição
npm run tauri build

# Build do instalador Windows (.msi)
npm run tauri build -- --bundles msi
```

## Requisitos

- Node.js e npm
- Rust e toolchain do Tauri (para build do app desktop)
- llama-server (binário do llama.cpp) disponível no sistema para rodar as instâncias

## Plataformas suportadas e roadmap

- **Windows**: único suporte atual (Windows 11). O backend usa APIs específicas do Windows (Job Object em `src-tauri/src/infra/process_win.rs`) e dados em `%APPDATA%\LlamaServerManager\`.
- **Linux**: não suportado. Inclusão planejada para uma versão futura. Pontos a tratar:
  - controle de processos e árvore de processos (process group / `/proc`) atrás de uma abstração por plataforma;
  - diretórios de dados e config (XDG);
  - bandeja do sistema (`libayatana-appindicator`);
  - leitura de VRAM (NVML funciona com driver NVIDIA; outras GPUs exigem novo provider);
  - empacotamento (AppImage/deb/rpm) e CI de release.

## Status do projeto

Versão **2.0.0** em desenvolvimento ativo na branch de redesign e multi-perfis, consolidando a nova interface em tema claro único, papéis multi-perfis, modo `Híbrido MoE` e API local opt-in.

## Regras deste projeto

Governança global em `~/.agents/rules/` (authorization, workflow, worktree, branch-naming, openspec-naming, tasks-structure, docker-isolation, graphify-update, graphify-pre-commit-rule).

Antes de qualquer commit/PR/Push: autorização explícita do usuário.

## Relacionado

- Projeto pai: [Genova](../../../../README.md)
- AGENTS.md deste projeto: [AGENTS.md](./AGENTS.md)
