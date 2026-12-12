<!--
SYNC IMPACT REPORT
- Version change: 3.0.0 → 4.0.0 (MAJOR: redefinição da guarda de VRAM de bloqueio rígido para aviso
  não-bloqueante com tolerância configurável; adoção de tema claro único descartando o tema escuro;
  autorização de API HTTP local opt-in em loopback; inclusão de funções de perfil e estimativa de RAM)
- Princípios/seções modificados:
  - I. Perfis de Ativação: funções (Principal/Auxiliar/Embedding) com portas padrão 11435/11436/11437,
    executável global com sobrescrita opcional por perfil, campo "Iniciar com o app", alias, batch/ubatch,
    aquecimento, embedding/pooling, seed opcional e campos de geração opcionais (omitidos quando vazios)
  - II. Gerenciamento de Processos, VRAM e Multi-instância: VRAM deixa de bloquear (aviso âmbar abaixo
    de reserva − tolerância, falha NVML vira aviso); estimativa inclui modelo + draft + mmproj + KV cache
    + cache MoE; estimativa/guarda de RAM; troca exclusiva de Principal (modal na UI, direta na API);
    identificação de processo externo na porta; auto-reassunção de perfis "Iniciar com o app"
  - III. Test-First no Backend Rust: testes cobrem estimativa de VRAM/RAM, dono da porta, migração,
    API local loopback e classificação W/E de logs
  - IV. Observabilidade: classificação explícita W=warn / E=error; logs em lote com buffer circular e
    lista virtualizada
  - V. Local-First e Privacidade: autorizada API HTTP local opt-in em loopback (127.0.0.1:11440)
  - VI. Integração Nativa com Windows: bandeja com atualização automática, VRAM e RAM em linhas separadas
  - VIII. Design System: tema claro único (#F6F5FB / #FFFFFF / #4B3FC4 / #0B7A52), fontes locais
    Plus Jakarta Sans + JetBrains Mono, menu superior na barra de título e linhas expansíveis;
    tema escuro descartado
  - IX. Especulação (MTP / Ngram) e Multimodal (mmproj): campos opcionais podem ficar vazios sem emitir
    flag (--parallel, --fit, --temp, --top-p, --top-k, --no-reasoning-preserve, --seed)
  - Restrições Técnicas e Fluxo de Desenvolvimento: SemVer + docs/<versão>/{design,prd}, Storybook no tema claro
- TODOs adiados: nenhum
-->

# Llama Server Manager Constitution

Aplicativo desktop Windows, construído com Tauri, que gerencia a ativação de múltiplas instâncias
do `llama-server` (llama.cpp) por função de perfil (Principal, Auxiliar e Embedding), com ativação
100% interna, estimativa de VRAM e RAM, API HTTP local opcional em loopback e observabilidade em
tempo real.

## Core Principles

### I. Perfis de Ativação: Multi-função, Padrão e Customizável

- O app MUST fornecer um **perfil padrão** não excluível e restaurável aos valores de fábrica a
  qualquer momento, além de permitir criar, duplicar, editar, renomear e excluir **perfis
  customizados**.
- O app MUST oferecer um caminho global do `llama-server.exe` em Configurações, usado por todos os
  perfis sem sobrescrita; cada perfil MAY sobrescrever o executável individualmente. O app MUST NOT
  empacotar (bundle) nem baixar binários ou modelos `.gguf`.
- Cada perfil MUST possuir uma **função** (`role`):
  1. **Principal** (`principal`, porta padrão `11435`);
  2. **Auxiliar** (`auxiliary`, porta padrão `11436`, "Iniciar com o app" habilitado por padrão);
  3. **Embedding** (`embedding`, porta padrão `11437`, exibe campos de `--embedding`, `--pooling`,
     `-b` e `-ub` e oculta campos de geração).
  Portas padrão são editáveis; ao criar um novo perfil, se a porta padrão da função já estiver
  ocupada por outro perfil, o app MUST sugerir a próxima porta livre.
- Toda ativação MUST ser executada internamente pelo app a partir dos argumentos do perfil; o app
  MUST NOT executar scripts externos (`.ps1`, `.bat` ou equivalentes).
- Cada perfil MUST selecionar um entre três modos de processamento equivalentes:
  1. **GPU** (`-ngl 999`): modelo carregado integralmente na GPU;
  2. **Somente CPU** (`-ngl 0`): execução sem uso de GPU;
  3. **Híbrido MoE** (`-ngl 999`, `-cmoe` e `--moe-cache-mib`): camadas na GPU e experts MoE na CPU.
  Nenhum modo bloqueia os demais. Offload parcial por contagem manual de camadas continua fora de escopo.
- Campos dedicados opcionais (`--alias`, `--parallel`, `--fit`, `--temp`, `--top-p`, `--top-k`,
  `--reasoning-budget`, `--no-reasoning-preserve`, `--seed`, `-b`, `-ub`, `--no-warmup`, `--jinja`,
  `--load-mode`, `--cache-type-k`, `--cache-type-v`) MUST omitir a flag quando vazios/não definidos,
  deixando valer o padrão do `llama.cpp`. Todas as flags gerenciadas por campos dedicados MUST
  constar em `RESERVED_FLAGS`.
- O parâmetro `--mmproj` é condicional (exige caminho `.gguf` válido quando preenchido, com opção
  `--no-mmproj-offload`). O parâmetro `--model-draft` é condicional (exige caminho `.gguf` válido
  quando preenchido, com `-ngld`, `--spec-type` e `--spec-draft-n-max`).
- Antes de ativar, o app MUST validar o perfil (existência dos arquivos configurados, porta válida
  1024–65535, contexto mínimo 128, confirmação explícita para exposição em rede) e MUST exibir o
  preview exato do vetor de argumentos.

**Rationale**: reproduzir 100% das configurações reais do `llama-server` sem scripts externos exige
campos dedicados por função e modo, com omissão limpa de flags não definidas para respeitar os
padrões da build local do `llama.cpp`.

### II. Gerenciamento de Processos, Memória (VRAM/RAM) e Multi-instância

- O app MUST permitir **múltiplas instâncias simultâneas** em portas distintas, limitadas a **no
  máximo 1 instância ativa por perfil**.
- Apenas **1 perfil `Principal`** MUST rodar por vez (compartilhando a porta padrão `11435`). Ao
  ativar outro perfil `Principal` pela interface com um `Principal` ativo, o app MUST exibir modal
  de confirmação ("Parar e ativar"); pela API local, a troca MUST ocorrer diretamente sem modal.
- O app MUST impedir a ativação simultânea de dois perfis com configuração idêntica diferindo
  apenas na porta, e MUST bloquear ativação quando a porta estiver ocupada por outra instância do
  app (exceto na troca de Principal) ou por processo externo.
- Quando a porta estiver ocupada por processo externo, o app MUST identificar PID e nome do
  processo e informar o usuário, sem encerrar processos que não pertençam ao app.
- Antes de cada ativação e em preview no editor, o app MUST calcular a **estimativa de VRAM e RAM**
  considerando modelo principal, draft, mmproj (quando na GPU), KV cache (contexto, slots e tipos
  K/V), cache MoE (no modo Híbrido) e margem:
  - **Reserva de VRAM (não-bloqueante)**: reserva configurável (mínimo 2 GiB) com tolerância
    configurável (padrão 500 MiB). Quando `VRAM livre − estimativa < (reserva − tolerância)` ou
    quando a leitura NVML falhar, o app MUST exibir aviso âmbar ("Pouca VRAM · faltam X GB" ou
    falha de leitura) e emitir alerta, **sem bloquear** o botão Ativar.
  - **Guarda de RAM**: para modos `Somente CPU` e `Híbrido MoE`, o app MUST comparar os pesos que
    ficam na RAM contra a RAM livre do sistema e alertar/bloquear quando exceder a RAM livre
    disponível.
- Perfis marcados com **"Iniciar com o app"** (`start_with_app`) MUST subir automaticamente na
  abertura do app (e ao iniciar com o Windows, se habilitado), passando pelas validações. Se uma
  validação impedir a subida (arquivo ausente ou porta ocupada), o app MUST abrir normalmente e
  sinalizar o erro na linha do perfil.
- Cada instância MUST ter controle individual e status visível: `stopped`, `starting`, `active`,
  `restarting` (tentativa N de 5), `error`, `stopping`. Status `active` MUST ser confirmado por
  `/health` retornando HTTP 200 com `status: "ok"`.
- Parar uma instância MUST encerrar a árvore de processos do `llama-server`. Ao sair do app com
  "Encerrar tudo e sair", todos os processos gerenciados (incluindo Auxiliares) MUST ser encerrados.
- Encerramentos inesperados MUST ser detectados e registrados com código de saída. O app MUST
  tentar reiniciar automaticamente até **5 vezes consecutivas** com backoff exponencial
  (2/4/8/16/32 s); paradas manuais MUST NOT disparar reinício; ativação saudável zera o contador;
  ao esgotar as 5 tentativas, o status MUST passar para `error` (inclusive para perfis "Iniciar com
  o app") e o usuário MUST ser avisado.

**Rationale**: modelos reais em GPU de 12 GB frequentemente operam perto do limite com transbordo
controlado pelo driver/llama.cpp; transformar a reserva de VRAM em aviso calibrado com tolerância
evita falsos bloqueios enquanto mantém visibilidade clara de VRAM e RAM.

### III. Test-First no Backend Rust (NON-NEGOTIABLE)

- Toda lógica do backend Rust (montagem de argumentos, validação e equivalência de perfis,
  migração de schema, estimativa de VRAM e RAM, detecção de dono da porta, API HTTP local, ciclo de
  vida e recuperação de processos, classificação de logs, persistência) MUST seguir TDD: teste
  escrito → teste falhando → implementação → refatoração.
- O ciclo de vida e a recuperação automática de processos MUST ser testados com integração usando o
  executável falso (`fake_llama_server`).
- A estimativa de VRAM e RAM MUST ter testes unitários cobrindo modos `GPU`, `Somente CPU` e
  `Híbrido MoE`, reserva + tolerância (aviso não-bloqueante), falha de leitura NVML (aviso) e RAM
  insuficiente, além de testes com traits simuladas (`VramProvider`, `RamProvider`, `PortOwnerProbe`).
- Classificadores de log (Princípio IV) MUST ter testes com amostras reais de saída do `llama.cpp`,
  incluindo linhas de aviso com prefixo `W` e erros com prefixo `E`.
- Nenhum PR que altere o backend MUST ser aceito sem testes cobrindo a mudança.

**Rationale**: gerenciar processos, memória, migrações de schema e API local é propenso a
regressões silenciosas; TDD e traits injetáveis garantem previsibilidade sem depender de GPU real
no CI.

### IV. Observabilidade: Tela "Logs", Erros e Tempo Ativo

- O app MUST oferecer tela de **Logs** somente leitura com modos Individual (abas por instância),
  Split e Visão Unificada, busca textual, filtros por nível (`info`, `warn`, `error`, `debug`),
  `stdout`, `stderr`, exibição de horário, cópia e exportação `.log`.
- A renderização de logs na UI MUST operar em lotes por quadro (`requestAnimationFrame`), com
  buffer circular limitado em memória e lista virtualizada, pausando o auto-scroll ao rolar para
  cima com contador de novas linhas e botão "Voltar ao vivo" — sem truncar o arquivo de log em disco.
- A classificação de saída MUST distinguir explicitamente avisos (`W` → `warn`, nunca em vermelho)
  de erros (`E` → `error`) e classificar no mínimo:
  - **Limite de contexto ultrapassado** (`context_limit_exceeded`, prioridade máxima): alerta com
    ações "Aumentar para N e reiniciar" (passando por validações/estimativa antes de derrubar a
    instância ativa), "Limpar KV Cache", "Ver Shell" e "Ajustar perfil";
  - falha ao carregar modelo, porta em uso, OOM/memória insuficiente, processo encerrado.
- Cada instância ativa MUST exibir tempo ativo (`HH:MM:SS`) e telemetria local (`t/s`, slots,
  saúde `/health`, PID e data/hora de ativação no detalhe expansível).
- A saída das instâncias MUST ser persistida localmente com rotação/limite configurável, e eventos
  de ciclo de vida do app MUST ser registrados em log estruturado.

**Rationale**: rajadas de saída do `llama.cpp` congelam a UI sem virtualização/lotes, e classificar
avisos `W` como erro mascara falhas reais.

### V. Local-First, Privacidade e API Local Loopback

- O app MUST funcionar 100% offline e MUST NOT enviar telemetria, analytics ou relatórios de erro
  para serviços externos. Fontes (`Plus Jakarta Sans`, `JetBrains Mono`) e ícones MUST ser
  bundlados localmente sem CDN.
- O app MUST NOT realizar requisições de rede de saída além das chamadas locais (`/health`,
  `/metrics`, `/slots`) às instâncias que gerencia.
- O app MAY expor uma **API HTTP local opt-in** (ativável em Configurações), estritamente vinculada
  a loopback (`127.0.0.1`, porta padrão `11440` configurável), para outros programas locais
  consultarem status (`GET /status`, `GET /status/{slug}`) e acionarem/pararem ou trocarem modelos
  (`POST /start/{slug}`, `POST /stop/{slug}`). A API MUST NOT escutar em interfaces externas.
- O host padrão das instâncias `llama-server` MUST ser `127.0.0.1`; expor em outra interface
  (ex.: `0.0.0.0`) MUST exigir confirmação explícita do usuário com aviso de segurança.
- Configurações, perfis e logs MUST ser armazenados apenas localmente (`%APPDATA%\LlamaServerManager`).

**Rationale**: ferramentas locais (IDEs, agentes e scripts do próprio desenvolvedor) precisam
consultar e alternar modelos de forma programática sem comprometer o isolamento 100% offline.

### VI. Integração Nativa com Windows

- O app MUST oferecer ícone na **bandeja do sistema (system tray)** com menu (sem agrupar por
  função) listando VRAM e RAM em linhas separadas, ações Ativar/Parar por perfil, abrir janela e
  "Encerrar tudo e sair".
- O menu e o tooltip da bandeja MUST atualizar automaticamente em toda transição de estado das
  instâncias (ativação saudável, parada, reinício, falha permanente, leitura de VRAM/RAM), sem
  depender de ação manual do usuário na bandeja.
- Fechar a janela principal MUST respeitar a preferência de minimizar para a bandeja quando houver
  instâncias ativas; "Encerrar tudo e sair" MUST encerrar todas as instâncias gerenciadas.
- Com a janela oculta, o app MUST emitir notificação nativa para estouro de limite de contexto e
  esgotamento das 5 tentativas de reinício.
- Ao abrir após encerramento abrupto, o app MUST detectar instâncias remanescentes por PID e
  creation time: perfis marcados com "Iniciar com o app" MUST ser reassumidos automaticamente sem
  modal; demais remanescentes MUST ser apresentados no modal para Reassumir ou Encerrar.
- **Iniciar com o Windows** MUST ser desativado por padrão (opt-in nas Configurações).
- O app MUST suportar Windows 10 e 11 x64.

**Rationale**: a bandeja é o ponto de controle diário em segundo plano; exibir VRAM e RAM separadas
e sincronizar automaticamente evita decisões baseadas em estado defasado.

### VII. Execução Segura e Simplicidade

- Processos MUST ser iniciados diretamente no binário `llama-server.exe` com vetor de argumentos
  (sem shell intermediário nem concatenação em string) para impedir injeção de comandos.
- Scripts externos em runtime são proibidos: o app MUST NOT executar `.ps1`, `.bat` ou
  interpretadores de script.
- As capabilities/permissões do Tauri MUST ser mínimas: o webview MUST NOT ter acesso direto a
  shell ou sistema de arquivos; toda operação privilegiada passa por comandos Rust validados.
- Funcionalidades novas MUST ser justificadas por necessidade real (YAGNI); complexidade
  adicional MUST ser registrada em "Complexity Tracking" no `plan.md`.

**Rationale**: spawn direto por vetor de argumentos e capabilities mínimas eliminam injeção de
shell e mantêm a superfície de segurança auditável.

### VIII. Design System, Tema Claro Único e Experiência do Usuário

- O app MUST implementar um **design system único em tema claro limpo**, conforme referência
  aprovada em `docs/2.0.0/design/telas-redesign.html` (fundo `#F6F5FB`, cartões `#FFFFFF`, borda
  `#E9E6F4`, primário `#4B3FC4`, verde exclusivo para estado ativo `#0B7A52`, âmbar para avisos
  `#8A5200`, vermelho para erro/destrutivo `#A31F1F`). O tema escuro anterior foi descartado.
- Todos os estilos MUST consumir tokens CSS centralizados (`--lsm-*`); cores hexadecimais literais
  em templates de componentes MUST ser eliminadas.
- A UI MUST usar **Angular Material + CDK** (incluindo virtual scroll para logs e dialogs/menus
  acessíveis) com estilização customizada fiel ao design system do app.
- A navegação MUST usar **menu superior integrado à barra de título própria** (marca, 4 abas:
  Instâncias, Perfis, Logs com badge LIVE, Configurações; status `DAEMON ATIVO`/`PRONTO`; chip de
  VRAM; controles de janela; áreas livres arrastáveis), responsivo abaixo de ~720 px.
- A tela **Instâncias** MUST usar cabeçalho de VRAM + RAM (com divisão por instância e chips de
  portas ativas) e lista compacta de linhas ordenadas por Principal → Embedding → Auxiliar, com
  detalhe expansível (PID, saúde, slots, ativado em, Copiar URL, Testar) e ação primária única
  (`Ativar` ou `Parar`; `Reiniciar` e `Limpar KV Cache` apenas quando ativa).
- A interface MUST ser **acessível** (WCAG 2.1 AA, contraste mínimo 4.5:1, navegação por teclado,
  foco visível, `role`, `aria-label` em botões só com ícone, live regions e estado nunca transmitido
  apenas por cor).
- O app MUST persistir **tamanho e posição da janela** entre sessões.
- A tipografia MUST usar **Plus Jakarta Sans** (UI) e **JetBrains Mono** (logs, portas, comandos,
  telemetria), bundladas localmente em `public/fonts/`, com ícones consistentes (Material Icons /
  SVG inline do design system).

**Rationale**: uma interface quieta por padrão, em tema claro de alto contraste e sem repetição de
cards/badges, reduz carga cognitiva e destaca imediatamente apenas estados que exigem ação.

### IX. Especulação (MTP / Ngram), Multimodal (mmproj) e Parâmetros Avançados

- Quando `--model-draft` estiver configurado, o app MUST validar a existência do arquivo `.gguf` e
  emitir `--model-draft`, `-ngld` (padrão `999` quando aplicável), `--spec-type` (quando definido) e
  `--spec-draft-n-max` (quando definido).
- Quando `--mmproj` estiver configurado, o app MUST validar a existência do arquivo `.gguf` e emitir
  `--mmproj`, além de `--no-mmproj-offload` quando marcada a opção de manter na CPU.
- Parâmetros opcionais (`--reasoning-budget`, `--no-reasoning-preserve`, `--parallel`, `--fit`,
  `--cache-type-k`, `--cache-type-v`, `--temp`, `--top-p`, `--top-k`, `--jinja`, `--load-mode`,
  `--alias`, `--seed`, `-b`, `-ub`, `--no-warmup`) MUST ser omitidos da linha de comando quando não
  preenchidos/desmarcados, exceto onde a semântica exigir flag explícita (ex.: `--no-warmup` quando
  "Aquecimento" estiver desmarcado, `--fit off` quando definido como `off`).
- Perfis de função `Embedding` MUST emitir `--embedding`, além de `--pooling`, `-b` e `-ub` quando
  configurados, sem impor valor padrão oculto de pooling (exibindo dica para consultar o model card).

**Rationale**: builds locais do `llama.cpp` evoluem rápido e combinam modelos distintos (Gemma 4
MTP, Qwen 3.6 MoE, Julia-1, Embeddings); só emitir flags explicitamente configuradas garante
fidelidade total aos comandos validados.

## Restrições Técnicas e Stack

- **Desktop**: Tauri 2.x, alvo Windows 10/11 x64.
- **Backend**: Rust (stable), com `cargo fmt` e `cargo clippy -- -D warnings` obrigatórios.
- **Frontend**: Angular 22 + TypeScript (`strict: true`, standalone components + Signals),
  Angular Material + CDK com tema claro customizado via tokens `--lsm-*`.
- **Catálogo de componentes**: Storybook para desenvolvimento e verificação visual dos componentes
  no tema claro.
- **Fontes e ícones**: `Plus Jakarta Sans`, `JetBrains Mono` e ícones locais (100% offline).
- **Leitura de hardware**: NVML local para GPU dedicada índice 0 (referência RTX 3060 12 GB) e API
  do sistema para RAM e detecção de dono de porta, atrás de traits injetáveis.
- **Estimativa de memória**: baseada nos tamanhos reais dos arquivos `.gguf` (modelo, draft,
  mmproj) + metadados GGUF quando disponíveis + cálculo de KV cache por contexto, slots e tipos K/V
  + cache MoE no modo Híbrido.
- **Persistência**: JSON versionado por `CURRENT_SCHEMA_VERSION` com migração automática, extração
  de `RESERVED_FLAGS` de `extra_args` legados, `atomic_write_bytes` e backup `config.json.bak`.
- **Comunicação**: comandos/eventos Tauri tipados entre webview e Rust + API HTTP local opt-in em
  `127.0.0.1`.
- **Versionamento e Documentação**: seguir Versionamento Semântico (`MAJOR.MINOR.PATCH`) em
  `feature/`, `bugfix/`, `hotfix/` e `release`; projetos com frontend MUST manter
  `docs/<versão>/design/` e `docs/<versão>/prd/`.

## Fluxo de Desenvolvimento e Quality Gates

- O desenvolvimento MUST seguir o fluxo Spec Kit: `specify` → `clarify` (quando necessário) →
  `plan` → `tasks` → aprovação explícita → `implement`.
- Todo `plan.md` MUST conter um "Constitution Check" verificando os Princípios I–IX antes e depois
  da fase de design.
- Gates obrigatórios antes de merge:
  - `cargo test`, `cargo fmt --check` e `cargo clippy -- -D warnings` sem falhas;
  - `npm run typecheck`, `npm run lint`, `npm run test` (Vitest) e `npm run test:e2e`
    (WebdriverIO) sem erros;
  - testes de integração do ciclo de vida e reinício de processos (`fake_llama_server`) passando;
  - testes unitários da estimativa de VRAM (não-bloqueante com tolerância e falha NVML), guarda de
    RAM, dono de porta, migração de schema, API local e classificação de logs passando;
  - verificação visual no Storybook (tema claro) e verificação manual de ausência de processos
    órfãos ao sair do app.
- Mudanças que afetem formato de perfis/configuração MUST incrementar `CURRENT_SCHEMA_VERSION` e
  incluir migração + teste de migração.

## Governance

- Esta constituição prevalece sobre quaisquer outras práticas do projeto. Em conflito, ela vence.
- **Emendas** MUST ser feitas via `/speckit-constitution`, com Sync Impact Report, justificativa e
  plano de migração para specs/planos existentes.
- **Versionamento** (SemVer):
  - MAJOR: remoção ou redefinição incompatível de princípios;
  - MINOR: novo princípio/seção ou expansão material de diretrizes;
  - PATCH: esclarecimentos e correções de redação.
- **Compliance**: toda revisão de PR MUST verificar aderência aos princípios; violações MUST ser
  corrigidas ou justificadas explicitamente em "Complexity Tracking".

**Version**: 4.0.0 | **Ratified**: 2026-11-18 | **Last Amended**: 2026-12-11
