# llama-server-manager

Gerenciador de servidor local **llama.cpp** — interface desktop (Angular + Tauri) para criar, configurar, iniciar, parar e monitorar instâncias de modelos LLM rodando localmente.

## O que é

Uma aplicação desktop que envolve servidores `llama-server` (llama.cpp), permitindo gerenciar múltiplos perfis/instâncias, cada um com seu próprio modelo, porta, GPU, parâmetros de contexto e persistência de histórico/conversa.

## Stack

| Camada | Tecnologia | Versão |
| ------ | ---------- | ------ |
| Frontend | Angular | 22 |
| Build / Empacotamento | Tauri | 2 |
| Linguagem | TypeScript | ~6.0 |
| Estilização | Tailwind CSS | 4 |
| Testes unitários | Vitest | 5 |
| E2E | WebdriverIO + Tauri service | 9 |
| Lint | ESLint (flat config) | 9 |

## Estrutura da pasta

```text
src/PROJETOS/DESIGN/
├── .agents/          # Skills e regras locais de IA (speckit, etc.)
├── .angular/         # Cache do Angular CLI
├── .github/          # CI / workflows
├── .specify/         # Especificações Speckit
├── dist/             # Build de saída (ignorado pelo git)
├── e2e/              # Testes E2E (WebdriverIO)
├── logs/             # Logs de runtime (ignorado pelo git)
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
└── README.md         # Este arquivo
```

## Scripts disponíveis

| Script | Descrição |
| ------ | --------- |
| `npm start` | Inicia o servidor de desenvolvimento Angular (`ng serve`) |
| `npm run build` | Gera build de produção Angular (`ng build`) |
| `npm run watch` | Build em modo watch (desenvolvimento) |
| `npm run test` | Roda testes unitários (Vitest via Angular) |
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

# Build de produção
npm run build

# Rodar app desktop completo (Tauri)
npm run tauri dev

# Build do app desktop para distribuição
npm run tauri build
```

## Requisitos

- Node.js e npm
- Rust e toolchain do Tauri (para build do app desktop)
- llama-server (binário do llama.cpp) disponível no sistema para rodar as instâncias

## Regras deste projeto

Governança global em `~/.agents/rules/` (authorization, workflow, worktree, branch-naming, openspec-naming, tasks-structure, docker-isolation, graphify-update, graphify-pre-commit-rule).

Antes de qualquer commit/PR/Push: autorização explícita do usuário.

## Relacionado

- Projeto pai: [Genova](../../../../README.md)
- AGENTS.md deste projeto: [AGENTS.md](./AGENTS.md)
