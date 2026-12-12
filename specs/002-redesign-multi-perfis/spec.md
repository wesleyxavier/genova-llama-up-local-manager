# Feature Specification: Redesign Visual (Tema Claro) e Multi-Perfis v2.0.0

**Feature Branch**: `feature/2.0.0-redesign-multi-perfis`

**Created**: 2026-12-11

**Status**: Ready for Planning

**Input**: PRD consolidado em `docs/2.0.0/prd/redesign-multi-perfis.md`, referência visual em `docs/2.0.0/design/telas-redesign.html` e decisões confirmadas na rodada de alinhamento (Constitution v4.0.0).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Configurar e Executar Perfis Multi-Função e Híbrido MoE sem Scripts Externos (Priority: P1)

Como desenvolvedor rodando modelos locais no Windows, quero configurar perfis por função (Principal, Auxiliar e Embedding) e por modo de execução (GPU, Somente CPU e Híbrido MoE) usando campos dedicados — incluindo draft/MTP, mmproj, KV cache K/V, batch, aquecimento, alias, seed opcional e parâmetros de geração/embedding — para dispensar completamente scripts `.ps1` externos e reproduzir os quatro perfis de referência (Gemma 4 12B MTP, Qwen 3.6 35B Híbrido, Julia-1 BF16 e Embedding v5-nano).

**Why this priority**: É o valor central do produto — sem campos dedicados, modo Híbrido e migração de schema, o usuário continua preso a scripts manuais fora do aplicativo.

**Independent Test**: Criar e salvar os quatro perfis de referência (Gemma 4 MTP, Qwen 3.6 Híbrido, Julia-1 Auxiliar e Embedding v5-nano) e conferir que o preview e o vetor de argumentos final reproduzem exatamente os parâmetros validados, sem texto livre em argumentos adicionais, preservando perfis antigos via migração automática.

**Acceptance Scenarios**:

1. **Given** um arquivo de configuração do schema anterior contendo `--cache-type-k q8_0 --cache-type-v q8_0` em argumentos extras, **When** o aplicativo abre na versão 2.0.0, **Then** a configuração é migrada automaticamente com backup prévio, movendo flags reconhecidas para os campos dedicados e atribuindo função `principal` e modo derivado de `-ngl`.
2. **Given** a tela de Perfis, **When** o usuário cria um perfil com função `Embedding`, **Then** a porta padrão `11437` é sugerida (ou a próxima livre), os campos de geração são ocultados e entram os campos de embedding (`pooling` sem padrão oculto + dica do model card, `batch` e `ubatch`).
3. **Given** o perfil Qwen 3.6 35B em modo `Híbrido`, **When** o usuário configura experts MoE na CPU, cache MoE em MiB, contexto 98304, KV cache K=`q8_0` / V=`q4_0`, draft max 6, temperatura `0.2`, 1 slot, `--fit off`, não preservar raciocínio e `--alias Qwen3.6-35B-A3B-UD`, **Then** o preview exibe o vetor exato de argumentos sem shell e nenhum campo vazio emite flag indevida.
4. **Given** o perfil Gemma 4 12B com draft MTP (`--spec-draft-n-max 4`, contexto 131072, KV `q8_0`/`q8_0`, `--alias Gemma-4-12b-it`) com `parallel`, `fit`, `temp`, `top_p`, `top_k` e `seed` vazios, **When** o usuário inspeciona a linha de comando, **Then** apenas as flags configuradas são emitidas, respeitando os padrões da build local.
5. **Given** o executável global configurado em Configurações, **When** o usuário altera o caminho global, **Then** todos os perfis sem sobrescrita individual passam a usar o novo executável automaticamente.

---

### User Story 2 - Orquestrar Multi-Instâncias, Estimativa de VRAM/RAM, Troca de Principal e Julia Automática (Priority: P1)

Como desenvolvedor que alterna modelos conforme a tarefa, quero rodar múltiplas instâncias simultâneas em portas distintas (ex.: Auxiliar/Julia + Embedding + Principal), receber avisos calibrados de VRAM sem falso bloqueio, ver avisos/bloqueios reais de RAM e porta ocupada por processo externo, trocar o Principal com confirmação na interface e subir perfis marcados como "Iniciar com o app" automaticamente.

**Why this priority**: Garante operação previsível em GPU de 12 GB + 64 GB RAM, elimina erros genéricos de porta e torna o perfil Auxiliar (`Julia-1`) pronto desde a abertura do app.

**Independent Test**: Ativar instâncias simultâneas em portas diferentes, testar cenário de VRAM abaixo da reserva descontada a tolerância (confirmando aviso âmbar com botão Ativar habilitado), testar porta ocupada por processo externo (confirmando identificação de PID e nome), trocar entre dois perfis Principal pela UI (confirmando modal "Parar e ativar") e reabrir o app com perfil `start_with_app` (confirmando subida automática e auto-reassunção após crash).

**Acceptance Scenarios**:

1. **Given** a reserva de VRAM em 2 GB e tolerância em 500 MB, **When** a estimativa de um perfil GPU ou Híbrido deixa menos de 1,5 GB livres (ou a leitura de VRAM falha), **Then** a linha exibe aviso âmbar ("Pouca VRAM · faltam X GB" ou falha de leitura), emite alerta e mantém o botão `Ativar` disponível.
2. **Given** um perfil `Somente CPU` ou `Híbrido` cujos pesos em RAM excedem a RAM livre do sistema, **When** o usuário tenta ativar, **Then** a ativação é bloqueada com mensagem específica informando a insuficiência de RAM.
3. **Given** um `llama-server.exe` iniciado fora do aplicativo ocupando a porta `11435`, **When** o usuário visualiza ou tenta ativar um perfil na porta `11435`, **Then** a linha exibe "Porta 11435 em uso por outro processo" com PID e nome, bloqueando a ativação sem encerrar o processo externo.
4. **Given** o perfil Principal `Qwen 3.6` ativo na porta `11435`, **When** o usuário clica em `Ativar` no perfil Principal `Gemma 4` pela interface, **Then** um modal de confirmação pergunta se deseja parar `Qwen 3.6` e ativar `Gemma 4`, sem afetar o Auxiliar (`Julia-1`) nem o `Embedding` ativos.
5. **Given** o perfil `Julia-1` marcado com "Iniciar com o app", **When** o aplicativo inicia (ou reabre após encerramento abrupto com o processo ainda vivo), **Then** o app sobe o perfil automaticamente ou reassume o processo existente (por PID e horário de criação) sem abrir o modal de remanescentes; se faltar arquivo ou porta, o app abre normalmente e sinaliza o erro na linha da Julia.
6. **Given** um alerta de estouro de contexto em instância ativa, **When** o usuário aciona "Aumentar para N e reiniciar", **Then** o novo contexto é validado contra as guardas de memória antes de derrubar a instância ativa.

---

### User Story 3 - Redesign Visual em Tema Claro Único, Navegação Superior e Bandeja Sincronizada (Priority: P1)

Como usuário diário do aplicativo desktop, quero uma interface limpa em tema claro único com menu superior na barra de título, barra de VRAM/RAM com divisão por instância, lista compacta expansível de instâncias, editor de perfis com estimativa de memória em tempo real e bandeja do sistema atualizada automaticamente com VRAM e RAM em linhas separadas.

**Why this priority**: Elimina a poluição visual e repetição de badges da versão anterior, corrige a dessincronização da bandeja e consolida a identidade visual aprovada em `docs/2.0.0/design/telas-redesign.html`.

**Independent Test**: Navegar pelas quatro abas (Instâncias, Perfis, Logs, Configurações) em larguras normal e estreita (< 720 px), validar estados de linha (Parado, Porta ocupada, Iniciando, Ativo expansível, Reiniciando, Erro, Encerrando), confirmar acessibilidade por teclado/`aria-*` e verificar que menu e tooltip da bandeja refletem transições automáticas com VRAM e RAM em linhas separadas.

**Acceptance Scenarios**:

1. **Given** a janela principal aberta, **When** o usuário visualiza o topo do aplicativo, **Then** vê uma faixa única contendo marca, 4 abas (Instâncias, Perfis, Logs com indicador `LIVE`, Configurações), status `DAEMON ATIVO` ou `PRONTO`, chip de VRAM e controles de janela, com áreas livres arrastáveis; abaixo de ~720 px as abas colapsam em menu acessível.
2. **Given** a tela Instâncias com perfis cadastrados, **When** a lista é renderizada, **Then** o cabeçalho mostra GPU + barra de VRAM dividida (Sistema + instâncias ativas), barra de RAM e chips de portas ativas; as linhas aparecem ordenadas por `Principal` → `Embedding` → `Auxiliar`, com ação primária única (`Ativar` ou `Parar`), `Reiniciar` e `Limpar KV Cache` somente quando ativa, e detalhe expansível (PID, saúde `/health`, slots, ativado em, `Copiar URL`, `Testar`).
3. **Given** a tela Perfis, **When** o usuário seleciona ou cria um perfil no seletor superior, **Then** o editor exibe seções organizadas (Identificação, Onde roda, Arquivos, Contexto e memória, Geração ou Embedding, Servidor e Avançado recolhido), painel lateral com estimativa de VRAM/RAM em tempo real e preview da linha de comando, `Salvar` como ação primária, `Salvar e ativar` secundária e `Restaurar padrão` uma única vez no menu.
4. **Given** uma instância sofrendo transição automática (ativação saudável, reinício ou falha permanente), **When** o estado muda sem interação na bandeja, **Then** o menu e o tooltip da bandeja atualizam sozinhos exibindo VRAM e RAM em linhas separadas e lista plana de perfis sem agrupamento por função.

---

### User Story 4 - Tela de Logs Fluida sob Rajada de Saída e Classificação Correta W/E (Priority: P2)

Como desenvolvedor diagnosticando carregamento e inferência de modelos, quero acompanhar logs ao vivo sem que a interface congele sob rajadas intensas de saída e ver avisos (`W`) destacados em âmbar (nunca em vermelho) separados de erros reais (`E`).

**Why this priority**: Corrige o congelamento da tela de logs e o falso destaque vermelho de avisos do `llama.cpp`, tornando o diagnóstico confiável.

**Independent Test**: Submeter uma rajada contínua de milhares de linhas de saída (misturando `I`, `W`, `E` e `CONTEXT_LIMIT_EXCEEDED`), confirmar que a UI permanece responsiva com linhas novas aparecendo sem interação manual, que rolar para cima pausa o auto-scroll exibindo "Pausado ao rolar · N linhas novas" + "Voltar ao vivo", e que nenhuma linha `W` é classificada como erro.

**Acceptance Scenarios**:

1. **Given** a tela Logs aberta nos modos `Individual`, `Split` ou `Unificada`, **When** o processo emite centenas de linhas por segundo, **Then** as linhas são processadas em lotes por quadro com lista virtualizada e buffer circular limitado em memória, mantendo a interface fluida sem truncar o arquivo `.log` em disco.
2. **Given** o usuário acompanhando logs ao vivo, **When** ele rola o terminal para cima, **Then** o auto-scroll pausa e o rodapé exibe o contador de novas linhas recebidas e o botão `Voltar ao vivo`.
3. **Given** linhas emitidas pelo `llama-server` com prefixo `W` (ou `WARN`/`warning`) e `E` (ou `ERROR`), **When** o classificador processa a saída, **Then** linhas `W` recebem nível `warn` (destaque âmbar) e apenas linhas `E`/falhas reais recebem nível `error` (destaque vermelho).

---

### User Story 5 - API HTTP Local Opt-In em Loopback para Automação de Modelos (Priority: P2)

Como desenvolvedor integrando editores e agentes locais (Cline, Roo Code, OpenCode, scripts locais), quero habilitar uma API HTTP estritamente em `127.0.0.1` nas Configurações para consultar quais modelos estão ativos e ligar, parar ou trocar o modelo Principal diretamente sem modal.

**Why this priority**: Permite automação local segura sem expor a máquina na rede e sem exigir cliques manuais ao alternar entre tarefas no IDE.

**Independent Test**: Habilitar a API local nas Configurações (porta padrão `11440`, configurável), chamar `GET /status`, `GET /status/{slug}`, `POST /start/{slug}` (incluindo troca direta de Principal) e `POST /stop/{slug}` em `127.0.0.1`, e confirmar que desativar a opção encerra o servidor HTTP local.

**Acceptance Scenarios**:

1. **Given** a API local desativada nas Configurações (padrão opt-in), **When** um cliente tenta conectar em `127.0.0.1:11440`, **Then** nenhuma porta está escutando.
2. **Given** a API local ativada em `127.0.0.1:11440`, **When** um cliente chama `GET /status` ou `GET /status/julia`, **Then** recebe resposta JSON com o estado atual dos perfis (ex.: `{"julia":"ativo","principal":"parado"}` e detalhes estruturados).
3. **Given** o perfil Principal `Qwen 3.6` ativo e a API local habilitada, **When** um cliente chama `POST /start/gemma`, **Then** o aplicativo para `Qwen 3.6` e sobe `Gemma` diretamente sem abrir modal de confirmação, retornando no JSON qual perfil foi parado e qual subiu.
4. **Given** um perfil ativo, **When** um cliente chama `POST /stop/{slug}`, **Then** o aplicativo encerra a instância e retorna o novo status.

---

### Edge Cases

- **Perfil padrão protegido**: tentativa de excluir ou renomear o perfil `default` continua bloqueada; `Restaurar padrão` restaura seus valores sem apagar perfis customizados.
- **Perfil ocupado**: tentativa de editar ou excluir perfil cujo status é `starting`, `active`, `restarting` ou `stopping` é bloqueada com mensagem clara.
- **Troca de Principal com erro no novo perfil**: ao trocar Principal (UI ou API), se o novo perfil falhar na validação de arquivo/configuração antes do spawn, o Principal atual NÃO deve ser derrubado.
- **Falha de leitura NVML**: sem driver/GPU acessível, a barra exibe aviso de indisponibilidade de VRAM, os perfis GPU/Híbrido exibem aviso âmbar e permanecem acionáveis (não-bloqueantes).
- **Conflito de porta na API local**: se a porta configurada para a API local (`11440`) já estiver em uso ao ativar, o app exibe erro claro ao salvar Configurações sem travar o gerenciamento de instâncias.
- **Encerramento com Julia ativa**: "Encerrar tudo e sair" encerra todas as instâncias gerenciadas, incluindo perfis marcados com "Iniciar com o app", e o modal de fechamento lista todas as instâncias ativas.
- **Falha permanente (5/5)**: mesmo perfis marcados com "Iniciar com o app" respeitam o limite de 5 tentativas consecutivas com backoff (2/4/8/16/32 s) e entram em status `erro` ao esgotar.
- **Host fora de loopback**: salvar perfil com host diferente de `127.0.0.1`/`localhost`/`::1` sem marcar "Confirmo expor este servidor na rede" é recusado.
- **Flags reservadas em argumentos extras**: tentar inserir qualquer flag coberta por campo dedicado em `extra_args` é rejeitado na validação com indicação do campo correto.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: O sistema MUST associar cada perfil a uma função (`principal`, `auxiliary` ou `embedding`) com portas padrão `11435`, `11436` e `11437`, respectivamente; ao criar um novo perfil, se a porta padrão já estiver usada por outro perfil, o sistema MUST sugerir a próxima porta livre.
- **FR-002**: O sistema MUST suportar três modos de processamento equivalentes por perfil: `gpu` (`-ngl 999`), `cpu_only` (`-ngl 0`) e `hybrid` (`-ngl 999`, `-cmoe` e `--moe-cache-mib` configurável em MiB). Nenhum modo MUST bloquear outro.
- **FR-003**: O sistema MUST suportar arquivos dedicados por perfil: modelo principal (`.gguf`, obrigatório), modelo draft/MTP opcional (`--model-draft`, `-ngld`, `--spec-type`, `--spec-draft-n-max`) e projetor multimodal opcional (`--mmproj` e `--no-mmproj-offload`). Arquivo inexistente MUST bloquear a ativação apontando o campo exato.
- **FR-004**: O sistema MUST suportar campos dedicados de contexto e memória: contexto (`-c`, mínimo 128), slots opcionais (`--parallel`), ajuste automático opcional (`--fit`), flash attention (`-fa on`), aquecimento (`--no-warmup` quando desmarcado), batch/ubatch opcionais (`-b`, `-ub`) e tipo de KV cache separado para K e V (`--cache-type-k`, `--cache-type-v`: `f16`, `bf16`, `q8_0`, `q4_0`).
- **FR-005**: O sistema MUST suportar campos dedicados de geração opcionais: `alias` (`--alias`), orçamento de raciocínio (`--reasoning-budget`), preservar raciocínio (`--no-reasoning-preserve` quando aplicável), temperatura (`--temp`), `top_p` (`--top-p`), `top_k` (`--top-k`), `threads` (`-t`), `seed` (`--seed`), template Jinja (`--jinja`) e modo de carga (`--load-mode`). Campos vazios MUST omitir a respectiva flag.
- **FR-006**: Perfis de função `embedding` MUST emitir `--embedding`, ocultar campos de geração no editor e exibir `pooling` (`--pooling`, sem valor padrão oculto, com dica para consultar o model card), `batch` (`-b`) e `ubatch` (`-ub`).
- **FR-007**: Todas as flags gerenciadas pelos campos dedicados acima MUST integrar `RESERVED_FLAGS`, bloqueando duplicidade em `extra_args`.
- **FR-008**: O sistema MUST manter um caminho global para o executável `llama-server` em Configurações, herdado por todos os perfis sem sobrescrita individual; cada perfil MAY definir sobrescrita própria.
- **FR-009**: O sistema MUST migrar automaticamente arquivos de configuração legados (`CURRENT_SCHEMA_VERSION` incrementado) com backup prévio (`config.json.bak`), promovendo flags reconhecidas de `extra_args` para os novos campos, definindo `role = principal`, derivando `mode` de `-ngl` e elevando executável comum para a configuração global.
- **FR-010**: O sistema MUST permitir múltiplas instâncias simultâneas em portas distintas (máximo 1 instância ativa por perfil e sem configurações idênticas ativas em portas diferentes). Apenas 1 perfil `principal` MUST rodar por vez: pela UI, ativar outro `principal` MUST abrir modal de confirmação ("Parar e ativar"); pela API local, a troca MUST ser direta.
- **FR-011**: O sistema MUST calcular a estimativa de VRAM e RAM (para preview no editor e antes do spawn) considerando modelo principal, draft, mmproj (quando na GPU), KV cache (contexto, slots e tipos K/V), cache MoE (no modo `hybrid`) e margem.
- **FR-012**: A reserva de VRAM (mínimo 2 GB, com tolerância configurável padrão 500 MB) MUST operar como aviso não-bloqueante: quando a VRAM livre menos a estimativa ficar abaixo de `(reserva − tolerância)` ou quando a leitura NVML falhar, o sistema MUST exibir badge âmbar com quanto falta (ou falha de leitura), emitir alerta e manter o botão `Ativar` disponível.
- **FR-013**: Para modos `cpu_only` e `hybrid`, o sistema MUST validar os pesos em RAM contra a RAM livre do sistema, bloqueando a ativação com mensagem específica quando a RAM livre for insuficiente.
- **FR-014**: Quando a porta de um perfil estiver ocupada por processo externo ao app, o sistema MUST identificar PID e nome do processo, exibir "Porta {N} em uso por outro processo" e bloquear a ativação sem encerrar o processo externo.
- **FR-015**: O sistema MUST oferecer o campo "Iniciar com o app" (`start_with_app`, padrão ativo para função `auxiliary`, sem chip visual dedicado na linha). Perfis marcados MUST subir automaticamente na abertura do app (e no autostart do Windows) e ser reassumidos automaticamente (por PID e horário de criação) após fechamento abrupto sem abrir o modal de remanescentes.
- **FR-016**: A barra de VRAM e a barra de RAM no cabeçalho da tela Instâncias MUST exibir o consumo dividido entre Sistema e cada instância ativa do app, além dos chips de portas ativas, atualizados periodicamente a cada 5 segundos.
- **FR-017**: O preview da linha de comando no editor MUST refletir exatamente o vetor de argumentos passado ao spawn direto (sem shell).
- **FR-018**: A tela Logs MUST renderizar linhas em lotes por quadro, com buffer circular limitado em memória e lista virtualizada, mantendo os modos `Individual`, `Split` e `Unificada`, filtros em linha única, pausa ao rolar com contador de novas linhas e botão "Voltar ao vivo", sem truncar os logs persistidos em disco.
- **FR-019**: O classificador de saída MUST mapear prefixo `W` do `llama.cpp` como `warn` (destaque âmbar, nunca vermelho) e `E` como `error`, preservando o alerta de `context_limit_exceeded` com a ação "Aumentar para N e reiniciar" passando pelas validações/estimativa antes de derrubar a instância ativa.
- **FR-020**: O sistema MUST implementar a interface em tema claro único (conforme `docs/2.0.0/design/telas-redesign.html`), com menu superior integrado à barra de título própria (marca, 4 abas, selo `DAEMON ATIVO`/`PRONTO`, chip de VRAM, controles de janela, responsivo < 720 px) e persistência de tamanho e posição da janela.
- **FR-021**: A tela Instâncias MUST exibir lista compacta de linhas ordenadas (`principal` → `embedding` → `auxiliary`), com ação primária única (`Ativar` ou `Parar`), `Reiniciar` e `Limpar KV Cache` somente quando ativa, menu secundário da linha (`Shell`, `Editar`, `Copiar URL`, `Testar`, `Duplicar`), detalhe expansível (PID, saúde, slots, ativado em, `Copiar URL`, `Testar`) e faixas inline para estados `Reiniciando` e `Erro`.
- **FR-022**: A tela Perfis MUST usar seletor superior com `Duplicar` e `Novo perfil`, editor em seções, painel lateral de estimativa de VRAM/RAM + linha de comando, `Salvar` como ação primária, `Salvar e ativar` secundária, `Restaurar padrão` uma única vez no menu, preservando validação de host/exposição em rede, porta (1024–65535) e contexto (mínimo 128).
- **FR-023**: A tela Configurações MUST manter salvamento explícito ("Nada é gravado até você salvar" + botão `Salvar alterações`), executável global, reserva de VRAM + tolerância em MB, timeout de inicialização (15–600 s), minimizar para bandeja, iniciar com Windows, pasta de dados, rotação/limpeza de logs, backup `.zip`, informações da build e configuração da API local. O aviso sobre encerramento MUST refletir o comportamento real sem prometer "zero processos órfãos" de forma absoluta.
- **FR-024**: A bandeja do sistema MUST sincronizar menu e tooltip automaticamente em toda transição de estado e atualização de memória, exibindo VRAM e RAM em linhas separadas e lista plana de perfis sem agrupamento por função.
- **FR-025**: O sistema MUST disponibilizar API HTTP local opt-in em `127.0.0.1` (porta padrão `11440`, configurável nas Configurações) expondo `GET /status`, `GET /status/{slug}`, `POST /start/{slug}` (com troca direta de Principal sem confirmação) e `POST /stop/{slug}`.
- **FR-026**: O sistema MUST preservar todas as funcionalidades baseline (modais de fechamento e remanescentes, alertas no topo de Instâncias e Logs, aviso rápido/toast, atributos `data-testid` existentes adaptados apenas onde o layout mudou) e cumprir acessibilidade WCAG 2.1 AA (teclado, foco visível, `role`, `aria-*`, estado além de cor).

### Key Entities

- **Profile**: Configuração completa de uma instância do `llama-server`, identificada por `id` e `slug`, com função (`role`), modo (`processing_mode`), flag `start_with_app`, executável opcional (herda o global se vazio), arquivos (`model_path`, `draft_model_path`, `mmproj_path`), parâmetros de memória/KV/MoE, geração, embedding, rede (`host`, `port`, `allow_network_exposure`) e `extra_args`.
- **AppSettings**: Preferências globais persistidas com versão de schema, incluindo `global_executable_path`, `vram_context_reserve_bytes`, `vram_tolerance_bytes`, `local_api_enabled`, `local_api_port`, opções de janela/bandeja, autostart, timeout e retenção de logs.
- **MemoryEstimate**: Resultado do cálculo de memória para um perfil (em edição ou antes do spawn), contendo breakdown de VRAM (camadas/modelo, KV cache, draft, mmproj, cache MoE, total), breakdown de RAM (pesos/experts MoE, total), status frente à reserva/tolerância (`ok`, `vram_low_warning`, `vram_unavailable_warning`, `ram_insufficient`) e déficit calculado em bytes.
- **InstanceState**: Estado vivo de execução de cada perfil (status, porta, função, modo, PID, uptime, telemetria, tentativas de reinício, flag `reattached`, erro/aviso ativo e dono externo da porta quando aplicável).
- **PortOwnerInfo**: Identificação do processo externo ocupando uma porta (`port`, `pid`, `process_name`, `is_managed`).
- **LocalApiResponse**: Contrato JSON das consultas e comandos da API HTTP loopback (`status`, perfis ativos/parados, perfil parado na troca, perfil iniciado).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% das flags dos perfis de referência validados (Gemma 4 12B MTP, Qwen 3.6 35B Híbrido, Julia-1 BF16 e Embedding v5-nano) são configuráveis via campos dedicados sem depender de argumentos adicionais em texto livre.
- **SC-002**: O usuário ativa ou troca um perfil existente em até 2 cliques a partir da tela Instâncias.
- **SC-003**: A estimativa de VRAM apresenta erro máximo de até 1 GB em relação ao consumo real medido para o perfil de referência Gemma 4.
- **SC-004**: Sob rajada contínua de saída (≥ 500 linhas/segundo), a tela Logs exibe novas linhas automaticamente sem congelar a interface e sem exigir interação do usuário.
- **SC-005**: 0% das linhas de aviso do `llama-server` (prefixo `W`) são classificadas ou destacadas como erro.
- **SC-006**: 100% dos perfis de configuração da versão 1.0.0 migram automaticamente para a versão 2.0.0 sem perda de dados e preservando backup intacto.
- **SC-007**: A bandeja do sistema reflete automaticamente toda transição de estado e leitura de VRAM/RAM em até 5 segundos, sem ação manual no menu da bandeja.
- **SC-008**: Clientes locais consultam status e realizam troca direta de modelo Principal via API loopback (`127.0.0.1`) em uma única requisição HTTP quando o recurso está habilitado, sem escutar em interfaces externas.

## Assumptions

- O usuário opera em Windows 10/11 x64 com uma única GPU dedicada monitorada via NVML (índice 0); suporte a multi-GPU permanece fora de escopo nesta versão.
- Conjuntos/presets agrupados de perfis ("Dia a dia", "Pesado" em um clique) ficam para etapa posterior (fora da v2.0.0).
- O `slug` usado na API local é derivado de forma determinística e única a partir do nome/id do perfil (normalizado em minúsculas ASCII com hífens, podendo também casar por prefixo único amigável ou `id`, detalhado no contrato `contracts/local-api.md`).
- As fontes `Plus Jakarta Sans` e `JetBrains Mono` serão extraídas/bundladas localmente em `public/fonts/` para manter o aplicativo 100% offline.
- A versão semântica da entrega é `2.0.0`, com artefatos de referência mantidos em `docs/2.0.0/design/` e `docs/2.0.0/prd/`.
