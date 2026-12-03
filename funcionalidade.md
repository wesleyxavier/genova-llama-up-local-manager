# Funcionalidades do llama-server-manager e caminho de cliques

Descrição baseada na leitura do código em `src/app/components/`, `src/app/services/instances.store.ts` e `src-tauri/src/app/tray.rs` (árvore atual, `master`). O redesign de UI (worktree `feature/001-redesign-ui-estetica`) pode alterar rótulos e posições.

App desktop Windows que gerencia instâncias do `llama-server` (llama.cpp). Não há rotas: a navegação é por abas na barra lateral (signal `activeTab`).

## 1. Mapa de navegação

```mermaid
flowchart TD
    APP([Janela principal]) --> TB[Barra de título]
    APP --> SB[Barra lateral]
    APP --> MAIN[Área principal]
    APP --> TRAY[(Bandeja do Windows)]

    TB --> TB1[Minimizar]
    TB --> TB2[Maximizar / Restaurar]
    TB --> TB3[Fechar]
    TB3 -->|instâncias ativas| MODAL_CLOSE{{Modal: Encerrar Llama Server Manager?}}
    MODAL_CLOSE --> C1[Cancelar]
    MODAL_CLOSE --> C2[Apenas Minimizar p/ Bandeja]
    MODAL_CLOSE --> C3[Encerrar Tudo e Sair]

    SB --> T1[Instâncias]
    SB --> T2[Perfis de Ativação]
    SB --> T3[Terminal & Logs]
    SB --> T4[Configurações]

    T1 --> INST[Painel de instâncias]
    T2 --> PROF[Lista de perfis + editor]
    T3 --> SHELL[Shell e logs]
    T4 --> SET[Configurações do app]

    INST --> I1[Atualizar]
    INST --> I2[+ Configurar / Novo Perfil]
    INST --> I3[Cartão da instância]
    INST --> I4[Barra de GPU / RAM / Port Pool]
    I2 --> PROF
    I3 --> A1[Ativar / Parar / Reiniciar]
    I3 --> A2[Shell]
    I3 --> A3[Editar]
    I3 --> A4[COPIAR / TEST]
    A2 --> SHELL
    A3 --> PROF

    TRAY --> TR1[Clique esquerdo: abrir janela]
    TRAY --> TR2[Menu: Ativar / Parar por perfil]
    TRAY --> TR3[Menu: Encerrar Tudo e Sair]

    APP -.->|ao iniciar, se houver processos remanescentes| MODAL_ORPH{{Modal: Instâncias Remanescentes}}
```

## 2. Estrutura da janela

| Região | Conteúdo |
| --- | --- |
| Barra de título (custom) | Logo, "Llama Server Manager", selo `DAEMON ATIVO` (com instâncias ativas) ou `PRONTO`, botões Minimizar, Maximizar e Fechar. Arrastar a janela pela área da esquerda. |
| Barra lateral | Quatro abas, selo `LIVE` na aba Terminal & Logs quando há instância ativa, painel "Status Cluster" (nº de instâncias ativas), nome da GPU e VRAM `usada/total`. |
| Área principal | Conteúdo da aba selecionada. Aviso âmbar no topo se a configuração carregada tiver `config_warning`. |
| Toast | Mensagem curta no canto inferior direito (ex.: "URL copiada"). |

## 3. Aba "Instâncias"

Caminho: **barra lateral → Instâncias** (aba aberta por padrão).

### 3.1 Cabeçalho

| Clique | Efeito |
| --- | --- |
| `↻ Atualizar` | Recarrega perfis, instâncias, VRAM e configurações. |
| `+ Configurar / Novo Perfil` | Vai para a aba Perfis de Ativação. |

Contador: "N Ativa(s) • M Parada(s)".

### 3.2 Banners

- **Alertas não reconhecidos** (ver seção 8).
- **Erro de ativação** (`action-error-banner`): código do erro e mensagem (ex.: VRAM insuficiente, porta em uso, arquivo ausente). Botão `Fechar`.

### 3.3 Cartão de instância

Um cartão por perfil. Mostra:

- PID (ou `OFFLINE`), porta, selo `GPU TOTAL` ou `SOMENTE CPU`, selo `REASSUMIDA` se o processo foi reassumido após falha do app;
- nome do perfil e selo de status: Parado, Iniciando, Ativo, Ativo (CPU), Reiniciando (n/5), Encerrando, Erro;
- telemetria: Saúde `/health`, Tempo Ativo, Velocidade (tokens/s), Slots ativos/total, TTFT;
- data/hora de ativação;
- modelo `.gguf` (nome do arquivo, `-c` contexto, tamanho em GB);
- endpoint `http://host:porta`.

Botões do cartão:

| Botão | Visível quando | Efeito |
| --- | --- | --- |
| `▶ Ativar` | Parado ou Erro | Inicia a instância (passa pelas guardas, seção 9). |
| `■ Parar` | Demais estados | Encerra a instância. Desabilitado em "Encerrando". |
| `↻ Reiniciar` | Demais estados | Reinicia a instância. |
| `Shell` | Sempre | Abre a aba Terminal & Logs já na instância. |
| `Editar` | Sempre | Abre a aba Perfis já no perfil. |
| `COPIAR` | Perfil existe | Copia a URL para a área de transferência. |
| `TEST` | Perfil existe | Chama `/health` e mostra "200 OK / Falha (status • latência)". |

Painéis condicionais:

- **Reiniciando automaticamente** (`restarting`): "tentativa N de 5", código de saída. Botões `Pular Backoff` e `Pausar Auto-Restart` / `Retomar Auto-Restart`.
- **Erro** (`error`): "Falha permanente (5/5 tentativas)" ou "Erro na instância", mensagem. Botões `Resetar e Tentar Novamente` e `Limpar Falha`.

### 3.4 Barra de GPU / RAM / Port Pool

- Nome da GPU, driver, temperatura, VRAM livre real e reserva mínima.
- Barra de VRAM usada (âmbar se livre < reserva).
- RAM do sistema e threads lógicas.
- Port Pool: chip por instância com porta, perfil, modo e PID.
- Sem leitura de VRAM: "PERFIS GPU BLOQUEADOS". Perfis Somente CPU continuam disponíveis.

## 4. Aba "Perfis de Ativação"

Caminho: **barra lateral → Perfis de Ativação**, ou `Editar` no cartão, ou `+ Configurar / Novo Perfil` na aba Instâncias, ou `Ajustar Perfil` em um alerta.

Layout: lista de perfis à esquerda, editor à direita.

### 4.1 Lista e topo

| Clique | Efeito |
| --- | --- |
| Item da lista | Seleciona o perfil e carrega no editor. Selo `Padrão` ou `Custom`, porta, contexto, `CPU`/`GPU`. |
| `+ Criar Novo Perfil` | Editor em modo de criação (nome "Novo Perfil", próxima porta livre a partir de 8080, executável copiado do primeiro perfil). |
| `↺ Restaurar Perfil Padrão de Fábrica` | Restaura o perfil `default`. |

### 4.2 Editor de perfil

**Binários e modelos**

- Nome do perfil (somente leitura no perfil padrão).
- Executável: campo de texto + `Explorar...` (seletor de arquivo, filtro `.exe`).
- Modelo: campo de texto + `Selecionar GGUF...` (filtro `.gguf`).

**Modo de processamento e parâmetros**

- Cartões exclusivos: `GPU` (`-ngl 999`, sujeito à guarda de VRAM) ou `Somente CPU` (`-ngl 0`). Sem divisão parcial.
- Contexto (`-c`, mín. 128), Threads (`-t`, opcional), Host (`--host`), Porta (`--port`, 1024–65535).
- Flash Attention (`--flash-attn on`).
- Host fora de loopback: aparece a caixa "Confirmo expor este servidor na rede". Sem marcá-la, o perfil não é aceito.
- Argumentos adicionais, separados por espaço. Flags reservadas (`-ngl`, `-m`, `-c`, `--host`, `--port`) são recusadas.

**Previsão da linha de comando** (`command-preview-text`): atualiza ao digitar. Execução é por vetor de argumentos, sem shell.

**Erro de validação**: caixa vermelha com campo e mensagem.

**Rodapé**

| Botão | Visível quando | Efeito |
| --- | --- | --- |
| `↺ Restaurar Padrão de Fábrica` | Perfil padrão | Restaura o perfil. |
| `Excluir Perfil` | Perfil custom já salvo | Exclui (negado se a instância estiver ocupada). |
| `Duplicar Perfil` | Perfil já salvo | Cria "Nome (Cópia)" com próxima porta livre. |
| `Salvar Alterações` | Sempre | Valida e salva. |
| `▶ Salvar e Ativar Agora` | Sempre | Salva, inicia a instância e volta à aba Instâncias. |

Regras: o perfil `default` não pode ser excluído. Perfil com instância ocupada não pode ser editado nem excluído.

## 5. Aba "Terminal & Logs"

Caminho: **barra lateral → Terminal & Logs**, ou `Shell` no cartão, ou `Ver Shell` em um alerta.

Saída `stdout`/`stderr` somente leitura, em tempo real, por instância.

| Controle | Efeito |
| --- | --- |
| `Aba Individual` / `Modo Split` / `Visão Unificada` | Uma instância por vez (com abas de seleção), grade com várias instâncias, ou fluxo único multiplexado com o nome do perfil em cada linha. |
| `AUTOSCROLL ON/OFF` | Alterna o autoscroll. |
| `Copiar` | Copia as linhas visíveis. |
| `Exportar .log` | Abre "Salvar como" e grava o log da instância selecionada. |
| `Limpar` | Apaga o histórico da instância selecionada. |
| Campo de filtro | Filtra por texto (sem diferenciar maiúsculas). |
| `Todos` / `Erros` / `Avisos` / `Info` / `Debug` | Filtro por nível. |
| `stdout` / `stderr` / `timestamps` | Mostra ou oculta cada fluxo e os horários. |

Linhas de erro e aviso têm destaque de cor. `CONTEXT_LIMIT_EXCEEDED` aparece em vermelho forte.

## 6. Aba "Configurações"

Caminho: **barra lateral → Configurações**. Nada é gravado até clicar em `Salvar Alterações`.

| Seção | Itens |
| --- | --- |
| Integração com Windows | "Minimizar para a Bandeja ao fechar"; "Iniciar com o Windows" (opt-in, desligado por padrão). |
| Ciclo de vida, segurança e VRAM | Reserva mínima de VRAM (GB, mín. 2); tempo limite de inicialização (15–600 s). |
| Armazenamento local e logs | Caminho do diretório de dados + `Abrir Pasta no Explorer`; tamanho máx. por log (MB, mín. 1); arquivos rotacionados (1–20); `Limpar Logs Antigos` (mostra arquivos removidos e MB liberados). |
| Informações da build | Versão do app, Tauri, frontend, plataforma. |
| Backup | `Exportar Backup (.zip)` e `Restaurar Backup (.zip)` (recarrega os perfis após restaurar). |

O painel lateral reforça: sem telemetria. Só há requisições locais a `/health`, `/metrics` e `/slots`.

## 7. Bandeja do sistema

Ícone na área de notificação do Windows 11. Pode ficar no menu de ícones ocultos até ser fixado.

| Ação | Efeito |
| --- | --- |
| Clique esquerdo no ícone | Restaura, mostra e foca a janela. |
| Clique direito → `Abrir Llama Server Manager` | Idem. |
| Clique direito → `● perfil (:porta) — Parar` | Para a instância (ativa, iniciando ou reiniciando). |
| Clique direito → `○ perfil (:porta) — Ativar` | Ativa a instância (parada, em erro ou encerrando). |
| Clique direito → `Encerrar Tudo e Sair` | Encerra todas as instâncias e fecha o app. |

Limitação conhecida: o menu e o tooltip só são atualizados após ações feitas pela própria bandeja ou por comandos. Mudanças feitas pelo supervisor (ativação saudável, reinício, falha permanente) não os atualizam até outra ação sincronizar.

## 8. Alertas

Banner no topo das abas Instâncias e Terminal & Logs.

| Tipo | Rótulo | Botões |
| --- | --- | --- |
| `context_limit_exceeded` | Alerta Prioritário: Estouro de Contexto | `Aumentar (-c N) e Reiniciar`, `Limpar KV Cache`, `Ver Shell`, `Ajustar Perfil`, `✕` |
| `restart_exhausted` | Falha Permanente (5/5) | `Ver Shell`, `Ajustar Perfil`, `✕` |
| Outros | Alerta de Execução | `Ver Shell`, `Ajustar Perfil`, `✕` |

`✕` dispensa o alerta. O tipo `vram_blocked` existe no código, mas nenhum ponto do backend o emite hoje.

## 9. Ciclo de vida da instância

```mermaid
stateDiagram-v2
    [*] --> Parado
    Parado --> Iniciando: Ativar (guardas OK)
    Parado --> Erro: Guarda falhou / spawn falhou
    Iniciando --> Ativo: /health = 200 e status ok
    Iniciando --> Reiniciando: processo caiu
    Ativo --> Reiniciando: processo caiu
    Reiniciando --> Iniciando: backoff 2/4/8/16/32 s
    Reiniciando --> Erro: 5 tentativas esgotadas
    Ativo --> Encerrando: Parar
    Iniciando --> Encerrando: Parar
    Reiniciando --> Encerrando: Parar
    Encerrando --> Parado
    Erro --> Iniciando: Resetar e Tentar Novamente
    Erro --> Parado: Limpar Falha
```

**Guardas antes de todo spawn** (inclusive em reinícios): arquivos existem, configuração ativa duplicada, porta livre, VRAM.

**Guarda de VRAM** (modo GPU): `VRAM livre − tamanho do modelo ≥ reserva` (mínimo 2 GiB). Falha de leitura bloqueia o modo GPU. Modo Somente CPU ignora a guarda.

**Reinício automático**: no máximo 5 consecutivos, com backoff de 2/4/8/16/32 s. Ativação saudável zera o contador. Parada manual não reinicia.

## 10. Modais

### 10.1 Encerrar Llama Server Manager?

Aparece ao clicar em **Fechar** (barra de título) quando há instâncias ativas, iniciando ou reiniciando. Lista instâncias com porta, modo e PID.

| Botão | Efeito |
| --- | --- |
| `✕` / `Cancelar` | Fecha o modal e mantém o app aberto. |
| `Apenas Minimizar p/ Bandeja` | Oculta a janela. Servidores continuam rodando. |
| `Encerrar Tudo e Sair` | Encerra todas as instâncias e o app. |

### 10.2 Instâncias Remanescentes Detectadas

Aparece ao abrir o app se encontrar processos `llama-server` de uma sessão anterior que terminou de forma abrupta. Identificação por PID **e** horário de criação. Para cada processo: PID, porta e `/health`.

| Botão | Efeito |
| --- | --- |
| `Encerrar` | Finaliza o processo remanescente. |
| `Reassumir Controle` | Reassume o processo. O cartão mostra o selo `REASSUMIDA`. |

## 11. Fluxos de uso

### 11.1 Primeira ativação

```mermaid
flowchart LR
    A[Barra lateral: Perfis de Ativação] --> B[Selecionar perfil ou + Criar Novo Perfil]
    B --> C[Explorar... e Selecionar GGUF...]
    C --> D[Escolher GPU ou Somente CPU]
    D --> E[Conferir previsão da linha de comando]
    E --> F[▶ Salvar e Ativar Agora]
    F --> G{Guardas}
    G -->|OK| H[Aba Instâncias: Iniciando]
    H --> I[Ativo após /health 200]
    G -->|Falha| J[Banner: Ativação bloqueada]
```

### 11.2 Diagnosticar falha

```mermaid
flowchart LR
    A[Aba Instâncias: cartão em Erro ou Reiniciando] --> B[Shell]
    B --> C[Filtro Erros / campo de busca]
    C --> D{Causa}
    D -->|Contexto| E[Aumentar -c e Reiniciar]
    D -->|Parâmetro| F[Editar perfil e Salvar e Ativar Agora]
    D -->|Transitória| G[Resetar e Tentar Novamente]
```

### 11.3 Sair sem derrubar os servidores

```mermaid
flowchart LR
    A[Fechar na barra de título] --> B{Há instâncias ativas?}
    B -->|Não| C[App fecha]
    B -->|Sim| D[Modal de encerramento]
    D --> E[Apenas Minimizar p/ Bandeja]
    E --> F[Ícone na bandeja]
    F --> G[Clique esquerdo: reabrir]
```

### 11.4 Backup e restauração

```mermaid
flowchart LR
    A[Configurações] --> B[Exportar Backup .zip]
    B --> C[Escolher destino]
    A --> D[Restaurar Backup .zip]
    D --> E[Escolher arquivo]
    E --> F[Perfis recarregados]
```

## 12. Atualização automática

- Eventos do backend atualizam a interface sem clique: mudança de estado, linhas de shell, alertas, telemetria, remanescentes e pedido de confirmação de fechamento.
- VRAM é consultada a cada 5 s.
- Tempo ativo é calculado no frontend a partir do horário de ativação.

## 13. Limitações conhecidas

- Somente Windows. Linux é roadmap (ver README).
- Pendências já registradas em `AGENTS.md`: bandeja desatualizada após ações do supervisor, tratamento de falha do Job Object, órfãos sem encerramento da árvore, `vram_blocked` sem emissor, acessibilidade (`aria-*`) quase ausente.
- Esta descrição reflete `master`. O redesign pode mudar textos e layout.
