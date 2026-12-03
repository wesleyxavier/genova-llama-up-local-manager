<!--
SYNC IMPACT REPORT
- Version change: 2.2.0 → 3.0.0 (MAJOR: remoção da proibição de divisão parcial GPU/CPU;
  introdução de modo híbrido MoE; novos princípios para MTP e mmproj; redefinição da
  guarda de VRAM com fórmula por modo)
- Princípios/seções modificados:
  - I. Perfis de Ativação: removida proibição de divisão parcial; adicionados modos
    GPU, Somente CPU e Híbrido (MoE na CPU); validação condicional de mmproj e MTP
  - II. Gerenciamento de Processos, VRAM e Multi-instância: fórmula de VRAM agora
    depende do modo (GPU / CPU / MoE híbrido); cache --moe-cache-mib conta na VRAM
    no modo híbrido
  - Restrições Técnicas e Stack: adicionados parâmetros --cmoe, --moe-cache-mib,
    --spec-type, --model-draft, --mmproj, --no-mmproj-offload, --reasoning-budget,
    --parallel, --fit, --cache-type-k/v, --ngld, --load-mode
- Adicionado: IX. Especulação (MTP / Ngram) e Multimodal (mmproj)
- TODOs adiados: nenhum
-->

# Llama Server Manager Constitution

Aplicativo desktop Windows, construído com Tauri, que gerencia a ativação de instâncias do
`llama-server` (llama.cpp) a partir de um perfil padrão e de perfis customizáveis, com ativação
100% interna, proteção de VRAM e tela "shell" dedicada por servidor.

## Core Principles

### I. Perfis de Ativação: Padrão + Customizável

- O app MUST fornecer um **perfil padrão** composto por: caminho do `llama-server.exe`, caminho
  do modelo `.gguf` principal e um conjunto padrão de argumentos de linha de comando (ex.: `-m`,
  `-c`, `--host`, `--port`).
- O usuário MUST apontar os caminhos do `llama-server.exe` e do `.gguf` principal já existentes
  em disco; o app MUST NOT empacotar (bundle) nem baixar binários ou modelos.
- O usuário MUST poder criar, duplicar, editar, renomear e excluir **perfis customizados**; o
  perfil padrão MUST NOT ser excluível, sendo restaurável aos valores de fábrica a qualquer
  momento.
- Toda ativação MUST ser executada internamente pelo app a partir dos argumentos do perfil; o app
  MUST NOT executar scripts externos (`.ps1`, `.bat` ou equivalentes).
- Cada perfil MUST selecionar um entre três modos de processamento:
  1. **GPU** (padrão): modelo carregado integralmente na GPU (`-ngl 999`); ou
  2. **Somente CPU** (configuração especial): execução sem uso de GPU (`-ngl 0`); ou
  3. **Híbrido MoE** (configuração especial): experts de Mixture of Experts mantidos na CPU
     (`-cmoe`) com reserva de cache GPU (`--moe-cache-mib`), enquanto o resto do modelo é
     carregado na GPU (`-ngl 999`).
- Antes de ativar, o app MUST validar o perfil (arquivos existem, porta válida, argumentos
  obrigatórios presentes) e MUST exibir a linha de comando final que será executada.
- Quando o modo **Híbrido MoE** estiver selecionado, o app MUST incluir `-cmoe` e
  `--moe-cache-mib` na linha de comando. O valor de `--moe-cache-mib` (em MiB) é configurável
  pelo usuário.
- O parâmetro `--mmproj` (caminho do modelo multimodal) é **condicional**: só é incluído na
  linha de comando se o usuário ativar explicitamente o mmproj no perfil. Quando ativado, o
  caminho do arquivo `.gguf` do mmproj é **obrigatório**.
- O parâmetro `--model-draft` (caminho do modelo draft para especulação MTP/ngram) é
  **condicional**: só é incluído na linha de comando se o usuário ativar explicitamente o MTP
  no perfil. Quando ativado, o caminho do arquivo `.gguf` do draft model é **obrigatório**.
- Quando o mmproj estiver ativado, a flag `--no-mmproj-offload` (manter o projector na CPU)
  é opcional e configurável pelo usuário.

**Rationale**: o valor central do produto é ativar o `llama-server` com um clique usando uma
configuração previsível, suportando tanto modelos convencionais quanto arquiteturas MoE com
experts na CPU e modelos com especulação multi-token, mantendo a execução sob controle total
do aplicativo.

### II. Gerenciamento de Processos, VRAM e Multi-instância

- O app MUST permitir **múltiplas instâncias simultâneas** do `llama-server`, limitadas a **no
  máximo 1 instância ativa por perfil**.
- O app MUST impedir a ativação de dois perfis simultâneos com configuração idêntica diferindo
  apenas na porta.
- Cada instância MUST usar uma **porta exclusiva**; o app MUST bloquear a ativação quando a porta
  já estiver em uso (por outra instância gerenciada ou por processo externo).
- Antes de cada ativação, o app MUST verificar a VRAM disponível conforme a fórmula do modo
  selecionado:
  - **Modo GPU**: `VRAM livre − tamanho do modelo ≥ reserva para contexto` (mínimo obrigatório
    de 2 GB, já descontando monitores, sistema e instâncias ativas). Se não couber ou se a VRAM
    não puder ser lida, a ativação GPU MUST ser bloqueada com explicação (perfis **Somente CPU**
    e **Híbrido MoE** permanecem disponíveis).
  - **Modo Somente CPU**: nenhuma verificação de VRAM é necessária.
  - **Modo Híbrido MoE**: `VRAM livre − tamanho do modelo (excluindo experts) −
    --moe-cache-mib ≥ reserva para contexto` (mínimo obrigatório de 2 GB). Se não couber ou se
    a VRAM não puder ser lida, a ativação Híbrido MoE MUST ser bloqueada com explicação.
- Cada instância MUST ter controle individual (iniciar, parar, reiniciar) e status visível:
  `parado`, `iniciando`, `ativo`, `reiniciando (tentativa N de 5)`, `erro`, `encerrando`.
- O status `ativo` MUST ser confirmado por verificação de saúde (endpoint `/health` do
  `llama-server`), não apenas pela existência do processo.
- Parar uma instância MUST encerrar toda a árvore de processos do `llama-server`. Ao sair do app,
  nenhum processo órfão MUST permanecer em execução.
- Encerramentos inesperados MUST ser detectados e registrados com o código de saída. O app MUST
  tentar reiniciar automaticamente até **5 vezes consecutivas**; paradas solicitadas pelo usuário
  MUST NOT disparar reinício; uma ativação bem-sucedida MUST zerar o contador; ao esgotar as 5
  tentativas, o status MUST passar para `erro` e o usuário MUST ser avisado.

**Rationale**: rodar múltiplos modelos em paralelo exige controle rígido de porta, de memória de
vídeo (deixando folga para contexto) e de recuperação automática sem gerar processos órfãos ou
loops infinitos de falha. O modo Híbrido MoE exige cálculo diferenciado porque os experts na CPU
não consomem VRAM, mas o cache `--moe-cache-mib` sim.

### III. Test-First no Backend Rust (NON-NEGOTIABLE)

- Toda lógica do backend Rust (montagem de argumentos, validação e equivalência de perfis, alocação
  de portas, guarda de VRAM, ciclo de vida e recuperação de processos, parsing/classificação de
  saída, persistência) MUST seguir TDD: teste escrito → teste falhando → implementação →
  refatoração.
- O ciclo de vida e a recuperação automática de processos MUST ser testados com integração usando um
  executável falso (fake `llama-server`) que simula inicialização, saída de logs, erros, quedas e
  encerramento.
- A guarda de VRAM MUST ser testada com leitor de VRAM simulado cobrindo folga suficiente, margem
  insuficiente (< 2 GB livres), falha de leitura e bypass em modo `Somente CPU`.
- Classificadores de erro (ver Princípio IV) MUST ter testes com amostras reais de saída.
- Nenhum PR que altere o backend MUST ser aceito sem testes cobrindo a mudança.

**Rationale**: gerenciar processos externos, portas e limites de VRAM é propenso a condições de
corrida e regressões silenciosas; testes automatizados são a única defesa confiável.

### IV. Observabilidade: Tela "Shell", Erros e Tempo Ativo

- Cada instância MUST possuir uma **tela "shell"** própria, estilo terminal somente leitura,
  exibindo em tempo real `stdout` e `stderr` daquele servidor, com rolagem, busca, filtro por
  nível e cópia/exportação.
- Erros MUST ser destacados visualmente e classificados. A classificação MUST incluir, no mínimo:
  - **Limite de contexto ultrapassado** (prioridade máxima): MUST gerar alerta visível com a
    instância afetada, horário e orientação acionável (ex.: aumentar `-c`/`--ctx-size`);
  - falha ao carregar modelo; porta em uso; memória/VRAM insuficiente; processo encerrado.
- Cada instância ativa MUST exibir **data/hora de ativação** e **tempo ativo** em formato de
  relógio (`HH:MM:SS`), atualizado a cada segundo.
- A saída das instâncias MUST ser persistida localmente com rotação/limite de tamanho configurável.
- O próprio app MUST registrar eventos de ciclo de vida (ativação, parada, tentativas de reinício,
  falha) em log estruturado.

**Rationale**: sem uma tela "shell" por servidor, o usuário não sabe o que está acontecendo na
instância nem identifica rapidamente estouros de contexto ou quedas.

### V. Local-First e Privacidade

- O app MUST funcionar 100% offline e MUST NOT enviar telemetria, analytics ou relatórios de
  erro para qualquer serviço externo.
- O app MUST NOT realizar requisições de rede além das chamadas locais (`/health`, `/metrics` e
  `/slots`) às instâncias que ele próprio gerencia.
- O host padrão das instâncias MUST ser `127.0.0.1`; expor em outra interface (ex.: `0.0.0.0`)
  MUST exigir ação explícita do usuário com aviso de segurança.
- Configurações, perfis e logs MUST ser armazenados apenas localmente (ex.: `%APPDATA%`).

**Rationale**: modelos locais são escolhidos justamente por privacidade e independência de rede.

### VI. Integração Nativa com Windows

- O app MUST oferecer ícone na **bandeja do sistema (system tray)** com: status das instâncias,
  iniciar/parar perfis, abrir janela principal e sair.
- Fechar a janela principal MUST minimizar para a bandeja quando houver instâncias ativas
  (comportamento configurável); "Sair" MUST encerrar todas as instâncias (Princípio II).
- Com a janela oculta, o app MUST emitir notificação do sistema para estouro de limite de contexto
  e para esgotamento das 5 tentativas de reinício.
- Ao abrir após encerramento abrupto, o app MUST detectar instâncias remanescentes iniciadas por
  ele e oferecer encerrá-las ou reassumir seu controle.
- **Iniciar com o Windows** MUST estar desativado por padrão (opt-in nas configurações).
- O app MUST suportar Windows 10 e 11 x64.

**Rationale**: um gerenciador de servidor é um utilitário de segundo plano; precisa ficar
acessível na bandeja, alertar sobre falhas críticas e evitar comportamento invasivo ou zumbis.

### VII. Execução Segura e Simplicidade

- Processos MUST ser iniciados diretamente no binário `llama-server.exe` com argumentos passados
  como lista (sem shell intermediário nem concatenação em string) para impedir injeção de comandos.
- Scripts externos são proibidos: o app MUST NOT executar arquivos `.ps1`, `.bat` ou interpretadores
  de script.
- As capabilities/permissões do Tauri MUST ser mínimas: o frontend MUST NOT ter acesso direto a
  shell ou sistema de arquivos; toda operação privilegiada passa por comandos Rust validados.
- Funcionalidades novas MUST ser justificadas por necessidade real (YAGNI); complexidade adicional
  MUST ser registrada na seção "Complexity Tracking" do plano.

**Rationale**: restringir a execução ao binário `llama-server.exe` com lista de argumentos elimina
superfície de injeção de shell e simplifica a auditoria de segurança.

### VIII. Design System, Consistência Visual e Experiência do Usuário

- O app MUST implementar um **design system único** com tokens de design (cores, tipografia,
  espaçamento, bordas, sombras) centralizados em temas claro e escuro, aplicados consistentemente
  em todos os componentes.
- A UI MUST ser construída com **Angular Material** como biblioteca de componentes base, com tema
  customizado que reflita a identidade visual do app (não o tema padrão do Material).
- Cada estado de componente (normal, hover, ativo, desabilitado, erro, carregando, vazio) MUST
  ter tratamento visual distinto e consistente em toda a aplicação.
- **Micro-interações** (transições, animações de feedback, loading states) MUST ser usadas com
  moderação para informar o usuário — animações decorativas sem propósito funcional MUST ser
  evitadas.
- A interface MUST ser **acessível**: contraste WCAG 2.1 AA (mínimo 4.5:1 para texto normal),
  navegação por teclado completa, foco visível em todos os elementos interativos e suporte a
  leitores de tela (aria-labels, roles, live regions).
- O layout MUST se adaptar suavemente ao redimensionamento da janela (design responsivo dentro
  do contêiner desktop), sem quebras visuais ou conteúdo cortado.
- O app MUST persistir **tamanho e posição da janela** entre sessões.
- A tela "shell" (Princípio IV) MUST usar tipografia monoespaçada com syntax highlighting visual
  para níveis de log (INFO, WARN, ERROR), preservando a legibilidade em ambos os temas.
- O **card de perfil/instância** na tela principal MUST exibir: nome, status com cor semântica
  (verde=ativo, amarelo=iniciando, vermelho=erro, cinza=parado), porta, modelo, tempo ativo e
  controles de ação, em layout limpo e sem poluição visual.
- **Ícones** MUST seguir um conjunto consistente (Material Icons) e MUST ter significado claro
  sem depender exclusivamente de cor para transmitir informação.

**Rationale**: ferramentas de desenvolvedor com múltiplas instâncias e status em tempo real
exigem hierarquia visual clara, feedback imediato e consistência para não gerar confusão ou
erros de operação. Um design system único elimina decisões visuais ad hoc e garante que a
estética evolua de forma coesa.

### IX. Especulação (MTP / Ngram) e Multimodal (mmproj)

- Quando um perfil ativa o **MTP (Multi-Token Prediction)** ou **ngram speculative decoding**,
  o app MUST incluir `--spec-type` (ex.: `draft-mtp`, `ngram-map-k4v`) e `--model-draft`
  (caminho do modelo draft `.gguf`) na linha de comando. O draft model é **obrigatório** quando
  o modo especulação está ativado.
- O app MUST expor `--spec-draft-n-max` (número de tokens a draftar) como campo configurável
  quando a especulação estiver ativa.
- Quando um perfil ativa o **mmproj (multimodal projector)**, o app MUST incluir `--mmproj`
  (caminho do modelo `.gguf` do projector) na linha de comando. O mmproj é **obrigatório**
  quando a multimodalidade está ativada.
- A flag `--no-mmproj-offload` (manter o projector na CPU) é opcional e configurável pelo
  usuário quando o mmproj está ativo.
- O parâmetro `--reasoning-budget` (orçamento de tokens para raciocínio/pensamento) é opcional
  e configurável pelo usuário. Valores: `-1` (ilimitado), `0` (fim imediato), ou número positivo
  de tokens.
- O parâmetro `--parallel` (número de slots do servidor) é opcional e configurável pelo usuário.
  O valor padrão é `-1` (auto).
- O parâmetro `--fit` (ajuste automático para caber na memória) é opcional e configurável pelo
  usuário (`on` ou `off`).
- O parâmetro `--cache-type-k` e `--cache-type-v` (tipos de cache KV para K e V) são opcionais
  e configuráveis pelo usuário (ex.: `q8_0`, `q4_0`, `f16`).
- O parâmetro `--load-mode` (modo de carregamento do modelo) é opcional e configurável pelo
  usuário (ex.: `auto`, `mmap`, `none`).
- O parâmetro `--ngld` (camadas GPU do draft model, `-ngld`) é incluído automaticamente quando
  a especulação está ativa, com valor padrão `999`.

**Rationale**: modelos com especulação multi-token e multimodalidade exigem parâmetros adicionais
que não se aplicam a todos os perfis. Torná-los condicionais mantém a interface limpa para usuários
que não precisam dessas funcionalidades, enquanto os disponibiliza quando ativados.

## Restrições Técnicas e Stack

- **Desktop**: Tauri 2.x, alvo Windows 10/11 x64.
- **Backend**: Rust (stable), com `cargo fmt` e `cargo clippy -- -D warnings` obrigatórios.
- **Frontend**: Angular 22 + TypeScript (standalone components + Signals, `strict: true`),
  Angular Material + CDK como design system base com tema customizado.
- **Catálogo de componentes**: Storybook para desenvolvimento e documentação visual dos
  componentes Angular, garantindo regressão visual detectável entre versões.
- **Ícones**: Material Icons (conjunto fechado e previsível).
- **Dependências externas**: `llama-server.exe` e modelos `.gguf` fornecidos pelo usuário;
  nenhum binário de terceiros é distribuído com o app.
- **Leitura de VRAM**: consulta local ao driver/API de GPU Windows para leitura da VRAM livre
  real de uma GPU dedicada única (hardware de referência: RTX 3060 12 GB).
- **Fórmula de KV cache**: o tamanho do KV cache é calculado com base nos tipos de cache
  configurados (`--cache-type-k`, `--cache-type-v`). Os tipos suportados incluem `q8_0`,
  `q4_0`, `f16` e outros reportados pelo `llama-server --help`. O app deve usar os metadados
  reais do modelo `.gguf` para calcular o tamanho exato.
- **Persistência**: arquivos de configuração locais versionados por schema, com migração
  automática entre versões do app e backup antes de migrar.
- **Comunicação UI ↔ backend**: exclusivamente via comandos e eventos Tauri tipados; saída da
  tela "shell" e status de instâncias MUST ser transmitidos por eventos (streaming), não por
  polling da UI.

## Fluxo de Desenvolvimento e Quality Gates

- O desenvolvimento MUST seguir o fluxo Spec Kit: `specify` → `clarify` (quando necessário) →
  `plan` → `tasks` → `implement`.
- Todo `plan.md` MUST conter um "Constitution Check" verificando os Princípios I–IX antes da
  fase de design e novamente após.
- Gates obrigatórios antes de merge:
  - `cargo test`, `cargo fmt --check` e `cargo clippy -- -D warnings` sem falhas;
  - `tsc --noEmit`, lint, testes unitários (Vitest) e E2E desktop (`WebdriverIO`) do frontend
    sem erros;
  - teste de integração do ciclo de vida e reinício de processos (fake `llama-server`) passando;
  - testes unitários da guarda de VRAM (reserva mínima de 2 GB, modo `Somente CPU` e modo
    Híbrido MoE) passando;
  - verificação manual de ausência de processos órfãos ao sair do app;
  - **consistência visual**: Storybook com pelo menos um smoke-test de cada componente e
    verificação visual manual nos temas claro e escuro antes de merge de mudanças de UI.
- Mudanças que afetem formato de perfis/configuração MUST incluir migração e teste de migração.

## Governance

- Esta constituição prevalece sobre quaisquer outras práticas do projeto. Em conflito, ela vence.
- **Emendas** MUST ser feitas via `/speckit-constitution`, com Sync Impact Report, justificativa e,
  quando aplicável, plano de migração para specs/planos existentes.
- **Versionamento** (SemVer):
  - MAJOR: remoção ou redefinição incompatível de princípios;
  - MINOR: novo princípio/seção ou expansão material de diretrizes;
  - PATCH: esclarecimentos e correções de redação.
- **Compliance**: toda revisão de PR MUST verificar aderência aos princípios; violações MUST ser
  corrigidas ou justificadas explicitamente em "Complexity Tracking".

**Version**: 3.0.0 | **Ratified**: 2026-11-18 | **Last Amended**: 2026-12-01
