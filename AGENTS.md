# HARNESS — llama-server-manager (PROJETOS/DESIGN)

Este arquivo é a fonte da verdade para agentes de IA que trabalham neste projeto. Cobre contexto para humanos e invariantes para agentes.

## ⛔ REGRA ABSOLUTA

NUNCA commit, push, ou create PR sem autorização explícita e direta do usuário nesta conversa.

- Antes de `git commit`
- Antes de `git push`
- Antes de criar PR via MCP
- Antes de qualquer alteração de estado do repositório

O usuário deve dizer explicitamente — "sim", "pode fazer", "vai lá" contam. Sinais ambíguos ("looks good", "seems fine") NÃO contam — pergunte para confirmar.

---

## Este Projeto

- **Nome**: `llama-server-manager`
- **Caminho**: `src/PROJETOS/DESIGN/` dentro do workspace Genova
- **Descrição**: Gerenciador de servidor local llama.cpp (Angular + Tauri)
- **Documentação**: `README.md` (este diretório)
- **Projeto pai**: Genova — `../../../../AGENTS.md`

---

## Regras Globais (válidas em qualquer repositório)

Vivem em `~/.agents/rules/` e `~/.agents/skills/`. Leia antes de commitar/propor mudanças.

| Rule | Caminho | Quando usar |
| ---- | ------- | ----------- |
| `authorization` | `~/.agents/rules/authorization.md` | Antes de commit/push/PR |
| `workflow` | `~/.agents/rules/workflow.md` | Sequência Proposta → Implementação → Encerramento |
| `worktree` | `~/.agents/rules/worktree.md` | Isolamento via git worktree, nunca `checkout -b` direto |
| `branch-naming` | `~/.agents/rules/branch-naming.md` | Prefixos `feature/`, `bugfix/`, `hotfix/` |
| `openspec-naming` | `~/.agents/rules/openspec-naming.md` | `c{timestamp}-{nome}` em changes |
| `tasks-structure` | `~/.agents/rules/tasks-structure.md` | Estrutura obrigatória em tasks.md |
| `docker-isolation` | `~/.agents/rules/docker-isolation.md` | Docker obrigatório para Java/Kotlin/Mobile |
| `graphify-update` | `~/.agents/rules/graphify-update.md` | `graphify update .` antes de PR |
| `graphify-pre-commit-rule` | `~/.agents/rules/graphify-pre-commit-rule.md` | Hook pre-commit atualiza grafo |

## Contexto do Repositório

- RTK filtra comandos do **Bash tool** (hook PreToolUse reescreve `git status` → `rtk git status`). Read/Grep/Glob bypassam o hook.
- Output grande (logs, git diff, test runners): use **Bash** → rtk filtra.
- Navegação de código (achar símbolo, ler arquivo p/ editar): Read/Grep/Glob OK.

## graphify

Conhecimento graph em `graphify-out/` (raiz do Genova).
- Para questões de código/arquitetura: `graphify query "<pergunta>"`, `graphify path "<A>" "<B>"`, `graphify explain "<conceito>"`.
- Após modificar código nesta sessão: `graphify update .` para manter o grafo atual.

## MCPs

- **Skill**: `/azure-mcp-setup` — startup, config e integração Agents Code.
- **Skill**: `/llama-local-ai` — Docker, modelo e integração VSCode/Agents Code (relevante para este projeto de servidor local llama.cpp).
- **Skill**: `/graphify` — query/path/explain sobre a base de código.

## Speckit (skills locais em `.agents/skills/`)

Disponíveis: `speckit-analyze`, `speckit-checklist`, `speckit-clarify`, `speckit-constitution`, `speckit-converge`, `speckit-implement`, `speckit-plan`, `speckit-specify`, `speckit-tasks`.

## Histórico de IA

Instruções completas em `~/.ia_history/SKILLS/history/SKILL.md`.
Índice: `~/.ia_history/INDEX.md`.
Ao encerrar trabalho relevante (spec, feature, bug, hotfix, decisão arquitetural, fix crítico): gere `~/.ia_history/Memories/YYYYMMDDHHmmss_<slug>.md` e adicione linha no `INDEX.md`.

## Respostas em PT-BR

Todas as respostas devem ser em PT-BR (regra do `CLAUDE.md` raiz do workspace).
