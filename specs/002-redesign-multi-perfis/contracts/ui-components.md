# Contrato de Componentes UI e Acessibilidade — v2.0.0

**Referência visual**: `docs/2.0.0/design/telas-redesign.html` (6 telas).
**Storybook**: cada primitiva em `src/app/ui/` e cada tela principal MUST ter arquivo `*.stories.ts` validado no tema claro.

---

## 1. Primitivas Reutilizáveis (`src/app/ui/`)

| Componente | Inputs / Props | Regras de Acessibilidade |
| --- | --- | --- |
| `lsm-action-button` | `variant: 'primary' \| 'secondary' \| 'danger' \| 'ghost'`, `iconOnly?: boolean`, `ariaLabel?: string`, `disabled?: boolean` | `min-height: 40px`, foco visível (`outline`), `aria-label` obrigatório se `iconOnly` |
| `lsm-status-pill` | `label: string`, `tone: 'neutral' \| 'active' \| 'warn' \| 'error' \| 'primary'` | Nunca depender só de cor: ícone/ponto cheio ou vazado + texto |
| `lsm-metric-bar` | `label: string`, `totalLabel: string`, `segments: { label, ratio, colorToken }[]` | `role="progressbar"` ou `aria-label` descritivo com legenda textual |
| `lsm-empty-state` | `icon: string`, `title: string`, `description: string` | Hierarquia de heading e CTA claro |
| `lsm-icon` | `name: string`, `size?: number` | `aria-hidden="true"` por padrão |

## 2. Telas e Modais (`src/app/components/`)

| Componente | Responsabilidade | `data-testid` preservados/novos |
| --- | --- | --- |
| `top-nav-bar.component.ts` | Substitui `nav-sidebar`: faixa única na barra de título (marca, 4 abas, selo `DAEMON ATIVO`/`PRONTO`, chip VRAM, minimizar/maximizar/fechar, colapso < 720 px, regiões arrastáveis). | `top-nav`, `nav-instances`, `nav-profiles`, `nav-shell`, `nav-settings`, `daemon-badge`, `vram-chip`, `nav-menu-toggle` |
| `gpu-status-bar.component.ts` | Cabeçalho da tela Instâncias: nome GPU, temp, reserva (aviso), barra VRAM segmentada (Sistema + instâncias), barra RAM segmentada (Sistema + instâncias), chips de Portas ativas. | `gpu-status-bar`, `vram-bar`, `ram-bar`, `port-pool` |
| `instance-panel.component.ts` | Cabeçalho (`Instâncias`, contagem ativas/paradas, `Atualizar`, `Novo perfil`), lista de linhas ordenadas (`principal` → `embedding` → `auxiliary`), detalhe expansível na linha ativa, faixas inline `Reiniciando` e `Erro`, menu `...` (`Shell`, `Editar`, `Copiar URL`, `Testar`, `Duplicar`). | `instance-list`, `instance-row-{id}`, `btn-start-{id}`, `btn-stop-{id}`, `btn-restart-{id}`, `btn-clear-kv-{id}`, `instance-menu-{id}`, `instance-details-{id}` |
| `profiles-view.component.ts` | Seletor superior de perfil + `Duplicar` + `Novo perfil` + menu `...` (`Restaurar padrão` única vez); seções (`Identificação`, `Onde roda`, `Arquivos`, `Contexto e memória`, `Geração` ou `Embedding`, `Servidor`, `Avançado` recolhido); painel lateral sticky com `Estimativa de memória` (VRAM + RAM + aviso âmbar) e `Linha de comando`; rodapé (`Excluir perfil`, `Salvar e ativar`, `Salvar`). | `profile-selector`, `btn-new-profile`, `btn-duplicate-profile`, `profile-editor`, `memory-estimate-card`, `command-preview`, `btn-save-profile`, `btn-save-activate`, `btn-delete-profile` |
| `shell-view.component.ts` | Modos `Individual`, `Split`, `Unificada`; abas de instâncias com ponto de status + porta; filtros em 1 linha (busca, `Todos`/`Erros`/`Avisos`/`Info`/`Debug`, checkboxes `stdout`, `stderr`, `horário`); `Copiar`, `Exportar .log`, `Limpar`; terminal com `CdkVirtualScrollViewport`, destaque âmbar `AVISO` e vermelho `ERRO`, rodapé `Pausado ao rolar · N linhas novas` + `Voltar ao vivo`. | `shell-view`, `shell-mode-single`, `shell-mode-split`, `shell-mode-unified`, `shell-filter-input`, `shell-viewport`, `shell-resume-live` |
| `settings-view.component.ts` | Cabeçalho (`Configurações`, "Nada é gravado até você salvar", `Salvar alterações`); cartões esquerda (`Executável do llama-server`, `Janela e inicialização`, `Memória e ciclo de vida` com reserva + tolerância + timeout + nota honesta sobre encerramento, `Dados e logs`); coluna direita (`API local` com exemplos e checkbox/porta, `Sem telemetria`, `Informações da build`, `Backup`). | `settings-view`, `btn-save-settings`, `input-global-executable`, `input-vram-reserve`, `input-vram-tolerance`, `toggle-local-api`, `input-local-api-port` |
| `alert-banner.component.ts` | Banner no topo de Instâncias e Logs para `context_limit_exceeded` (`Aumentar para N e reiniciar`, `Limpar KV Cache`, `Ver Shell`, `Ajustar perfil`), `vram_blocked` (aviso), `restart_exhausted` e `error`. | `alert-banner`, `btn-increase-ctx-restart` |
| `switch-principal-modal.component.ts` | Modal "Trocar para {perfil}?" exibindo o Principal ativo que será parado + `Parar e ativar` e `Cancelar`, com nota "Pela API a troca é direta, sem este modal". | `switch-principal-modal`, `btn-confirm-switch-principal` |
| `close-confirm-modal.component.ts` | Modal visual claro "Encerrar o Llama Manager?" listando instâncias ativas (`Apenas minimizar para a bandeja`, `Encerrar tudo e sair`, `Cancelar`). | `close-confirm-modal`, `btn-minimize-tray`, `btn-shutdown-exit` |
| `orphan-recovery-modal.component.ts` | Modal visual claro "Instâncias remanescentes detectadas" (`Reassumir controle`, `Encerrar`) com nota de auto-reassunção de perfis `Iniciar com o app`. | `orphan-recovery-modal`, `btn-reattach-orphan`, `btn-terminate-orphan` |
