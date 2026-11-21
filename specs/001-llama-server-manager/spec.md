# Feature Specification: Llama Server Manager

**Feature Branch**: `001-llama-server-manager`

**Created**: 2026-11-18

**Status**: Draft

**Input**: User description: "Aplicativo Windows em Tauri que vai gerenciar a ativação de
llama-server, tendo modelo + script padrão e também customizável. Múltiplas instâncias com porta
exclusiva; execução local sem telemetria; logs visíveis (stdout/stderr) incluindo erros,
principalmente limite de contexto ultrapassado; tempo ativo como relógio e data/hora de ativação;
ícone na bandeja e iniciar com o Windows (opt-in)."

## Clarifications

### Session 2026-11-18

- Q: Como o app conhece a porta no modo script externo? → A: Não haverá modo script externo.
  Toda ativação é interna (perfil de argumentos gerenciado pelo app), e cada servidor tem uma
  tela "shell" própria mostrando em tempo real o que está acontecendo nele.
- Q: Um perfil pode ter mais de uma instância simultânea? → A: Não, 1 instância por perfil.
  Também não podem rodar ao mesmo tempo dois servidores com a mesma configuração diferindo só
  na porta. Antes de ativar, o app verifica se o modelo cabe na VRAM disponível deixando pelo
  menos 2 GB livres para contexto; por isso, às vezes só será possível rodar 1 servidor.
- Q: O app deve reiniciar automaticamente uma instância que cai? → A: Sim, até 5 tentativas;
  se todas falharem, o usuário é avisado.
- Q: Como estimar a memória do modelo? → A: Pelo tamanho do arquivo do modelo; o tamanho de
  contexto não entra na conta além da reserva fixa de 2 GB. A conta usa a VRAM realmente livre
  (ex.: RTX 3060 de 12 GB com ~1 GB já usado pelos monitores → precisa sobrar 2 GB após o modelo).
- Q: Permitir modelo parcialmente na CPU? → A: Não. Perfis rodam com o modelo inteiro na GPU;
  a única exceção é um perfil especial "somente CPU". Divisão GPU+CPU não é permitida.
- Q: Hardware de referência? → A: Uma única GPU dedicada NVIDIA RTX 3060 de 12 GB.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Ativar o servidor com o perfil padrão (Priority: P1)

Na primeira execução, o usuário informa onde estão o executável do llama-server e o arquivo de
modelo em seu computador. O app cria o **perfil padrão** com argumentos pré-definidos. Com um
clique em "Ativar", o app verifica se o modelo cabe na memória de vídeo, sobe o servidor e mostra
o status "ativo" somente quando o servidor está realmente pronto para responder, junto com a
data/hora de ativação e o tempo ativo correndo como um relógio. Um clique em "Parar" encerra o
servidor por completo.

**Why this priority**: É o valor central do produto: ligar e desligar o llama-server sem abrir
terminal nem lembrar argumentos. Sozinha, já é um MVP útil.

**Independent Test**: Instalar o app, apontar executável e modelo, clicar em "Ativar", confirmar
que o servidor responde na porta configurada e que o relógio de tempo ativo avança; clicar em
"Parar" e confirmar que nenhum processo do servidor permanece em execução.

**Acceptance Scenarios**:

1. **Given** o app sem configuração, **When** o usuário seleciona um executável e um modelo
   existentes, **Then** o perfil padrão é criado e fica pronto para ativação.
2. **Given** o perfil padrão válido e memória de vídeo suficiente, **When** o usuário clica em
   "Ativar", **Then** o status passa por "iniciando" e só muda para "ativo" quando o servidor
   confirma estar saudável.
3. **Given** uma instância ativa, **When** o usuário observa o painel, **Then** vê a data/hora de
   ativação, o tempo ativo no formato HH:MM:SS atualizando a cada segundo, e métricas locais
   (status `/health`, velocidade `t/s`, latência `TTFT`, slots alocados e uso de VRAM).
4. **Given** uma instância ativa, **When** o usuário clica em "Parar", **Then** o servidor e todos
   os seus processos filhos são encerrados e o status volta para "parado".
5. **Given** o executável ou o modelo não existe mais no caminho salvo, **When** o usuário tenta
   ativar, **Then** a ativação é bloqueada com mensagem indicando qual arquivo está ausente.
6. **Given** o usuário alterou o perfil padrão, **When** escolhe "Restaurar padrão", **Then** os
   argumentos voltam aos valores de fábrica (os caminhos de arquivo escolhidos são mantidos).
7. **Given** uma instância ativa, **When** o usuário clica em "Testar endpoint" ou "Copiar URL",
   **Then** o app executa verificação imediata de `/health` ou copia o endereço local para a área
   de transferência.

---

### User Story 2 - Acompanhar o servidor pela tela "shell" e ser alertado sobre erros (Priority: P1)

Cada servidor tem sua própria tela "shell", no estilo de um terminal, que mostra em tempo real
tudo o que aquele servidor escreve (saída normal e saída de erro). Erros aparecem destacados e
classificados. Quando uma requisição ultrapassa o limite de contexto, o app exibe um alerta
evidente informando a instância afetada e sugerindo aumentar o tamanho de contexto.

**Why this priority**: Sem visibilidade, o usuário não sabe por que o servidor falhou. O estouro
de contexto é o erro mais frequente e o que o usuário pediu explicitamente para destacar.

**Independent Test**: Ativar uma instância com contexto pequeno, abrir sua tela "shell", enviar
uma requisição maior que o contexto e verificar que o alerta de "limite de contexto ultrapassado"
aparece com orientação e que a linha correspondente está destacada na tela "shell".

**Acceptance Scenarios**:

1. **Given** uma instância ativa, **When** o servidor escreve qualquer linha de saída, **Then** a
   linha aparece na tela "shell" daquela instância em até 1 segundo.
2. **Given** várias instâncias ativas, **When** o usuário abre a tela "shell", **Then** pode
   visualizar uma instância isolada por aba, em modo Split (multi-console lado a lado) ou em
   visão unificada (streams combinados com identificação da instância).
3. **Given** a tela "shell" aberta, **When** o usuário filtra por nível ("todos", "info", "avisos",
   "erros"), canal (`stdout`/`stderr`), timestamps ou busca um texto, **Then** apenas as linhas
   correspondentes são exibidas.
4. **Given** o servidor registra estouro de limite de contexto, **When** o erro é detectado,
   **Then** o app exibe alerta destacado com nome da instância, horário, sugestão de ajuste do
   tamanho de contexto e ações rápidas para aumentar `-c` e reiniciar, ajustar o perfil ou
   limpar o KV cache do slot, mesmo que a tela "shell" esteja fechada.
5. **Given** falhas como modelo inválido, porta ocupada ou memória insuficiente, **When** ocorrem,
   **Then** cada uma é exibida com sua classificação e mensagem compreensível.
6. **Given** a tela "shell", **When** o usuário escolhe "Copiar" ou "Exportar", **Then** obtém o
   conteúdo em texto.

---

### User Story 3 - Recuperação automática quando o servidor cai (Priority: P1)

Se um servidor ativo encerra sem que o usuário tenha pedido, o app tenta reiniciá-lo
automaticamente, até 5 vezes. Se todas as tentativas falharem, o app para de tentar, marca a
instância com "erro" e avisa o usuário.

**Why this priority**: Mantém o servidor disponível sem intervenção e evita que falhas passem
despercebidas.

**Independent Test**: Ativar uma instância, finalizar o processo do servidor externamente e
verificar que o app o reinicia; repetir com um modelo que sempre falha e verificar que, após 5
tentativas, o app desiste e avisa o usuário.

**Acceptance Scenarios**:

1. **Given** uma instância ativa, **When** o servidor encerra inesperadamente, **Then** o app
   registra o código de saída na tela "shell" e inicia uma nova tentativa de ativação.
2. **Given** uma tentativa de reinício bem-sucedida, **When** o servidor fica saudável, **Then**
   o status volta para "ativo" e o contador de tentativas é zerado.
3. **Given** 5 tentativas consecutivas falharam, **When** a quinta falha, **Then** o app não tenta
   mais, define o status como "erro" e avisa o usuário com o motivo da última falha.
4. **Given** o usuário clicou em "Parar", **When** o servidor encerra, **Then** nenhum reinício
   automático é feito.
5. **Given** o reinício automático em andamento, **When** o usuário observa o painel, **Then** vê
   o número da tentativa atual (ex.: "tentativa 2 de 5") e pode pausar o reinício automático,
   pular a espera (backoff) ou forçar reinício imediato.
6. **Given** uma instância em estado de falha permanente (5 de 5), **When** o usuário corrige o
   problema, **Then** pode limpar a falha/desbloquear ou resetar o contador e tentar novamente.

---

### User Story 4 - Criar perfis customizados (Priority: P2)

O usuário avançado cria perfis próprios: duplica o padrão e ajusta configurações (modelo, modo de
processamento GPU ou somente CPU, tamanho de contexto, porta, etc.). Antes de ativar, o app
mostra exatamente o comando que será executado.

**Why this priority**: Atende usuários que trocam de modelo ou têm configurações específicas, mas
depende da base entregue pelas histórias P1.

**Independent Test**: Criar um perfil customizado com outro modelo e outra porta, ativá-lo e
confirmar que o servidor sobe com os argumentos definidos.

**Acceptance Scenarios**:

1. **Given** a lista de perfis, **When** o usuário cria, duplica, renomeia, edita ou exclui um
   perfil customizado, **Then** a alteração é salva e persiste após reiniciar o app.
2. **Given** um perfil em edição, **When** o usuário altera argumentos, **Then** a
   pré-visualização mostra a linha de comando final atualizada.
3. **Given** um perfil com argumento obrigatório ausente ou porta inválida, **When** o usuário
   tenta salvar ou ativar, **Then** a ação é bloqueada com indicação do campo inválido.
4. **Given** o perfil padrão, **When** o usuário tenta excluí-lo, **Then** a exclusão é impedida
   (apenas restauração é permitida).
5. **Given** um perfil em edição, **When** o usuário escolhe o modo de processamento, **Then** só
   há duas opções: "GPU" (modelo inteiro na GPU) ou "somente CPU"; não existe opção de dividir o
   modelo entre GPU e CPU.
6. **Given** um perfil em edição, **When** o usuário ajusta os parâmetros dedicados de
   inferência, **Then** pode configurar Threads (`-t`), Flash Attention (`--flash-attn`) e
   argumentos adicionais, além de contexto (`-c`), host e porta, vendo tudo refletido na
   pré-visualização do comando.

---

### User Story 5 - Rodar várias instâncias com proteção de VRAM (Priority: P2)

O usuário ativa simultaneamente perfis diferentes (por exemplo, um modelo de chat e um de código),
cada um em sua própria porta. Antes de cada ativação, o app verifica se o modelo cabe na memória
de vídeo livre deixando pelo menos 2 GB de sobra para contexto. Se não couber, a ativação é
bloqueada — por isso, dependendo do tamanho dos modelos, pode ser possível rodar apenas 1.

**Why this priority**: Caso de uso real pedido pelo usuário, mas o app já entrega valor com uma
única instância.

**Independent Test**: Ativar dois perfis pequenos com portas distintas e confirmar que ambos
respondem; em seguida, tentar ativar um terceiro perfil cujo modelo não cabe na VRAM restante e
confirmar que a ativação é bloqueada com explicação.

**Acceptance Scenarios**:

1. **Given** dois perfis com configurações e portas distintas e VRAM suficiente, **When** ambos
   são ativados, **Then** ambos ficam "ativos", cada um com seu relógio, data/hora de ativação e
   tela "shell".
2. **Given** um perfil que já possui instância ativa, **When** o usuário tenta ativá-lo
   novamente, **Then** a ação não está disponível (1 instância por perfil).
3. **Given** um perfil ativo, **When** o usuário tenta ativar outro perfil com a mesma
   configuração, diferindo apenas na porta, **Then** a ativação é bloqueada informando que já
   existe servidor com essa configuração.
4. **Given** uma porta já em uso (por outra instância ou outro programa), **When** o usuário tenta
   ativar um perfil com essa porta, **Then** a ativação é bloqueada informando o conflito.
5. **Given** VRAM livre insuficiente para o modelo mais a reserva de 2 GB, **When** o usuário
   tenta ativar, **Then** a ativação é bloqueada mostrando a memória necessária, a disponível e
   quais instâncias ativas estão ocupando memória.
6. **Given** várias instâncias ativas, **When** o usuário para uma delas, **Then** apenas ela é
   encerrada e a VRAM liberada passa a contar para novas ativações.
7. **Given** uma RTX 3060 de 12 GB com ~1 GB ocupado pelos monitores (~11 GB livres), **When** o
   usuário ativa um perfil GPU com modelo de 9,5 GB, **Then** a ativação é bloqueada (sobrariam
   ~1,5 GB, abaixo da reserva de 2 GB); com modelo de 8 GB, a ativação é permitida.
8. **Given** um perfil "somente CPU", **When** o usuário o ativa, **Then** a verificação de VRAM
   não é aplicada e o modelo não usa a GPU.

---

### User Story 6 - Uso em segundo plano pela bandeja do sistema (Priority: P3)

O usuário fecha a janela e o app continua na bandeja do sistema, de onde pode ver o status das
instâncias, ativar/parar perfis, abrir a janela ou sair. Opcionalmente, configura o app para
iniciar junto com o Windows.

**Why this priority**: Conforto de uso diário; não bloqueia o valor principal.

**Independent Test**: Com uma instância ativa, fechar a janela, confirmar que o ícone na bandeja
permanece, parar a instância pelo menu da bandeja, e então escolher "Sair" e confirmar que nada
fica em execução.

**Acceptance Scenarios**:

1. **Given** instâncias ativas, **When** o usuário fecha a janela principal, **Then** o app
   permanece na bandeja (comportamento configurável).
2. **Given** o menu da bandeja, **When** o usuário o abre, **Then** vê o status de cada instância
   e pode ativar/parar perfis, abrir a janela e sair.
3. **Given** o usuário escolhe "Sair", **When** há instâncias ativas, **Then** todas são
   encerradas antes de o app fechar, sem deixar processos órfãos.
4. **Given** uma instalação nova, **When** o usuário abre as configurações, **Then** "Iniciar com
   o Windows" está desativado, e ao ativá-lo o app passa a iniciar no login.
5. **Given** a janela oculta na bandeja, **When** ocorre estouro de contexto ou esgotam-se as
   tentativas de reinício, **Then** o usuário recebe uma notificação do sistema.

---

### Edge Cases

- O executável selecionado não é um llama-server válido ou falha imediatamente ao iniciar.
- O arquivo de modelo é corrompido ou incompatível: cada tentativa falha com a classificação
  "falha ao carregar modelo" e, após 5 tentativas, o usuário é avisado.
- O servidor nunca fica saudável: após o tempo limite de inicialização, a tentativa conta como
  falha.
- Outro programa passa a consumir VRAM depois da ativação e o servidor cai por falta de memória:
  o reinício automático refaz a verificação de VRAM e, se não couber, a tentativa conta como
  falha.
- A VRAM livre não pode ser lida (ex.: falha do driver): perfis GPU são bloqueados com mensagem
  explicativa; perfis "somente CPU" continuam disponíveis.
- O app é encerrado de forma abrupta (travamento ou finalização forçada): na próxima abertura,
  o app detecta instâncias remanescentes que ele iniciou e oferece encerrá-las ou reassumi-las.
- Caminhos com espaços ou caracteres especiais (acentos) em executável ou modelo.
- O usuário pede para expor o servidor fora da máquina local: exige confirmação com aviso de
  segurança.
- Saída muito volumosa: a tela "shell" permanece responsiva e o armazenamento respeita o limite
  definido.
- Arquivo de configuração corrompido: o app avisa e restaura a partir do último backup válido.

## Requirements *(mandatory)*

### Functional Requirements

**Perfis**

- **FR-001**: O sistema MUST permitir que o usuário selecione o executável do llama-server e o
  arquivo de modelo já existentes no computador; o sistema MUST NOT baixar nem incluir esses
  arquivos.
- **FR-002**: O sistema MUST fornecer um perfil padrão com argumentos pré-definidos, que não pode
  ser excluído e pode ser restaurado aos valores de fábrica.
- **FR-003**: Usuários MUST poder criar, duplicar, renomear, editar e excluir perfis customizados.
- **FR-004**: Toda ativação MUST ser feita internamente pelo app a partir dos argumentos do
  perfil; o sistema MUST NOT executar scripts externos.
- **FR-005**: O sistema MUST validar o perfil antes de salvar e de ativar (arquivos existentes,
  porta válida, campos obrigatórios) e indicar o campo inválido.
- **FR-006**: O sistema MUST exibir a linha de comando final antes da ativação.
- **FR-007**: Perfis e configurações MUST persistir entre reinicializações do app.

**Instâncias e recursos**

- **FR-008**: O sistema MUST permitir múltiplas instâncias simultâneas, cada uma de um perfil
  diferente e em porta exclusiva.
- **FR-009**: Cada perfil MUST ter no máximo 1 instância ativa.
- **FR-010**: O sistema MUST impedir a ativação de um perfil cuja configuração seja idêntica à de
  uma instância ativa, desconsiderando a porta.
- **FR-011**: O sistema MUST impedir a ativação quando a porta estiver em uso por qualquer
  processo.
- **FR-012**: Antes de cada ativação de perfil GPU (inclusive reinícios automáticos), o sistema
  MUST verificar se VRAM livre real − tamanho do arquivo do modelo ≥ reserva para contexto
  (mínimo 2 GB); caso contrário, MUST bloquear a ativação exibindo memória necessária,
  disponível e as instâncias que estão ocupando VRAM.
- **FR-012a**: Cada perfil MUST ter um modo de processamento: "GPU" (modelo inteiro na GPU,
  padrão) ou "somente CPU" (configuração especial, sem uso de GPU e sem verificação de VRAM). O
  sistema MUST NOT permitir divisão do modelo entre GPU e CPU.
- **FR-013**: Cada instância MUST ter controles individuais de ativar, parar e reiniciar, e status
  visível: parado, iniciando, ativo, reiniciando (tentativa N de 5), erro, encerrando.
- **FR-014**: O status "ativo" MUST ser atribuído somente após confirmação de que o servidor está
  saudável; se isso não ocorrer dentro do tempo limite de inicialização, a tentativa MUST ser
  considerada falha.
- **FR-015**: Parar uma instância MUST encerrar o servidor e todos os seus processos filhos.
- **FR-016**: Ao sair do app, todas as instâncias MUST ser encerradas, sem processos órfãos.
- **FR-017**: Encerramentos inesperados MUST ser detectados e registrados com o código de saída.
- **FR-018**: Após encerramento inesperado, o sistema MUST tentar reiniciar a instância até 5
  vezes consecutivas; uma ativação bem-sucedida zera o contador; paradas solicitadas pelo
  usuário MUST NOT disparar reinício.
- **FR-019**: Esgotadas as 5 tentativas, o sistema MUST definir o status "erro" e avisar o
  usuário com o motivo da última falha, permitindo limpar a falha e desbloquear nova ativação.
- **FR-019a**: Durante o ciclo de reinício automático, o sistema MUST permitir ao usuário pausar
  o auto-restart, pular o tempo de espera (backoff) ou forçar reinício imediato.
- **FR-019b**: O sistema MUST expor controle manual de verificação imediata de saúde ("Testar
  endpoint") e cópia da URL local da instância.

**Observabilidade**

- **FR-020**: O sistema MUST exibir, para cada instância ativa, a data/hora de ativação e o tempo
  ativo no formato HH:MM:SS, atualizado a cada segundo.
- **FR-021**: Cada instância MUST ter uma tela "shell" própria, no estilo terminal e somente
  leitura, exibindo em tempo real toda a saída normal e de erro daquele servidor, com rolagem
  automática configurável, busca, filtros por nível e canal (`stdout`/`stderr`), exibição de
  horários, cópia, limpeza e exportação; a tela MUST também oferecer modo Split (multi-console)
  e visão unificada das instâncias ativas.
- **FR-022**: O sistema MUST destacar e classificar erros, no mínimo: limite de contexto
  ultrapassado, falha ao carregar modelo, porta em uso, memória insuficiente e processo encerrado.
- **FR-023**: Ao detectar estouro de limite de contexto, o sistema MUST exibir alerta destacado
  com a instância afetada, horário, sugestão de aumentar o tamanho de contexto, atalho para
  aumentar `-c` e reiniciar, atalho para editar o perfil e ação de limpar o KV cache do slot.
- **FR-024**: A saída das instâncias MUST ser armazenada localmente com limite de tamanho e
  quantidade de arquivos rotacionados configuráveis, permitindo limpar logs antigos e abrir a
  pasta de dados no Windows Explorer.
- **FR-024a**: O sistema MUST exibir telemetria local em tempo real das instâncias ativas
  (velocidade `t/s`, latência `TTFT`, slots alocados via `/metrics` e `/slots` locais) e do
  hardware local (VRAM usada/livre, temperatura e driver da GPU, uso de RAM do sistema e threads
  de CPU) além do mapa de portas ocupadas/livres (port pool).

**Privacidade e segurança**

- **FR-025**: O sistema MUST funcionar sem conexão com a internet e MUST NOT enviar telemetria ou
  dados a serviços externos.
- **FR-026**: Por padrão, o servidor MUST aceitar conexões apenas da máquina local; expor a outras
  máquinas MUST exigir confirmação explícita com aviso de segurança.

**Integração com Windows**

- **FR-027**: O sistema MUST oferecer ícone na bandeja com status das instâncias, ativar/parar
  perfis, abrir janela e sair.
- **FR-028**: Fechar a janela com instâncias ativas MUST manter o app na bandeja (configurável).
- **FR-029**: "Iniciar com o Windows" MUST estar desativado por padrão e poder ser ativado nas
  configurações.
- **FR-030**: Com a janela oculta, o sistema MUST emitir notificação do sistema para estouro de
  contexto e para esgotamento das tentativas de reinício.
- **FR-031**: Ao abrir após um encerramento abrupto, o sistema MUST detectar instâncias que ele
  iniciou e que continuam em execução, oferecendo encerrá-las ou reassumir seu controle.
- **FR-032**: O sistema MUST permitir exportar e restaurar um pacote de backup local (`.zip`)
  contendo perfis e configurações do aplicativo.

### Key Entities

- **Perfil**: configuração nomeada de ativação. Atributos: nome, tipo (padrão/customizado),
  modo de processamento (GPU/somente CPU), caminho do executável, caminho do modelo, argumentos
  (tamanho de contexto, threads, flash attention, host, porta e extras). Dois perfis são "de
  mesma configuração" quando todos os atributos, exceto nome e porta, são iguais.
- **Instância**: execução de um perfil (no máximo 1 por perfil). Atributos: perfil de origem,
  porta, status, data/hora de ativação, tempo ativo, tentativas de reinício, código de saída,
  identificação do processo, VRAM estimada.
- **Entrada de saída (shell)**: linha produzida por uma instância. Atributos: instância, horário,
  origem (saída normal/erro), nível, texto, classificação de erro (se houver).
- **Alerta**: evento destacado derivado da saída ou de mudança de status. Atributos: tipo (ex.:
  limite de contexto, tentativas esgotadas), instância, horário, mensagem e orientação.
- **Configurações do app**: iniciar com o Windows, minimizar para bandeja, limite de armazenamento
  da saída, tempo limite de inicialização, reserva de VRAM para contexto (mínimo 2 GB).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Um usuário novo, com executável e modelo já no computador, ativa o primeiro
  servidor em menos de 2 minutos após abrir o app pela primeira vez.
- **SC-002**: A partir do perfil já configurado, ativar ou parar uma instância exige no máximo
  1 clique na janela ou 2 cliques na bandeja.
- **SC-003**: 100% dos estouros de limite de contexto reproduzidos em teste geram alerta visível em
  até 2 segundos após ocorrerem.
- **SC-004**: Linhas de saída aparecem na tela "shell" em até 1 segundo após serem produzidas.
- **SC-005**: Em 100% dos testes de "Parar" e "Sair", nenhum processo do servidor permanece em
  execução.
- **SC-006**: Em 100% dos testes, nenhuma ativação é permitida quando a VRAM livre restante ficaria
  abaixo de 2 GB.
- **SC-007**: Em 100% das quedas simuladas, o app inicia o reinício automático em até 5 segundos,
  e o usuário é avisado em 100% dos casos em que as 5 tentativas falham.
- **SC-008**: O app opera com a rede desconectada sem perda de funcionalidade e sem nenhuma
  tentativa de conexão externa.
- **SC-009**: O relógio de tempo ativo diverge no máximo 1 segundo do tempo real após 1 hora.

## Assumptions

- Usuários são pessoas técnicas que já possuem o llama-server e modelos baixados.
- Valores de fábrica do perfil padrão: modo GPU (modelo inteiro na GPU), tamanho de contexto
  4096, host local (127.0.0.1) e porta 8080; ajustáveis pelo usuário.
- Hardware de referência: uma única GPU dedicada NVIDIA RTX 3060 de 12 GB, com ~1 GB já ocupado
  pelos monitores; múltiplas GPUs estão fora do escopo do MVP.
- A memória do modelo é aproximada pelo tamanho do arquivo de modelo; a VRAM livre é a medida
  real no momento da ativação, já descontando monitores, outras aplicações e instâncias ativas.
- O tamanho de contexto escolhido no perfil não entra no cálculo de VRAM além da reserva de 2 GB.
- A reserva de 2 GB para contexto é o mínimo; o usuário pode aumentá-la, mas não reduzi-la abaixo
  de 2 GB.
- O intervalo entre tentativas de reinício é curto e crescente (ex.: 2 s, 4 s, 8 s...), para não
  sobrecarregar o sistema.
- Tempo limite padrão de inicialização: 120 segundos (modelos grandes podem demorar a carregar);
  configurável.
- Limite padrão de armazenamento da saída: 10 MB por instância; configurável.
- A detecção de estouro de contexto e demais erros baseia-se nas mensagens que o próprio
  llama-server escreve em sua saída.
- Plataforma alvo: Windows 10 e 11 (64 bits); outras plataformas estão fora do escopo.
- Métricas de inferência (`t/s`, `TTFT`, slots) são obtidas localmente via endpoints `/metrics` e
  `/slots` do próprio `llama-server` (iniciado com `--metrics`), sem acesso externo à internet.
- Fora do escopo: scripts externos, download de modelos ou binários, interface de chat, envio de
  comandos interativos pela tela "shell" e atualização automática do app.
- Interface do app em português (pt-BR).
