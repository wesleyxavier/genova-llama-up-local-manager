# Feature Specification: Redesign visual da interface (estética)

**Feature Branch**: `001-redesign-ui-estetica` (branch não criada nesta etapa)

**Created**: 2026-11-20

**Status**: Draft

**Input**: User description: "Vamos mudar o design UI do app. Vamos melhorar a estética." + referência visual em [instancias-referencia.png](./assets/instancias-referencia.png)

## Análise da referência visual

A referência mostra a tela **Instâncias** em tema escuro, com: barra de título personalizada
(nome do app + indicador "Pronto"), navegação lateral (Instâncias, Perfis de ativação, Terminal e
logs, Configurações), cabeçalho com ações "Atualizar" e "+ Configurar / Novo perfil", contagem de
instâncias ativas/paradas, card de instância (status, porta, GPU, tempo ativo, velocidade, modelo,
URL com "Copiar"/"Testar", botões "Ativar", "Shell", "Editar") e painel de recursos (GPU, VRAM,
reserva de contexto, RAM, CPU e pool de portas).

Pontos de atenção identificados na análise:

- Textos secundários (rótulos, "Ativado: —", "Velocidade", "Offline") parecem ter baixo contraste
  sobre o fundo escuro; precisam ser verificados contra o mínimo WCAG AA.
- O mockup mostra apenas tema escuro; a constituição (Princípio VIII) exige também tema claro.
- Itens sem correspondência direta com a constituição ou com funcionalidade existente: "Velocidade",
  "Cluster" e "Pool de portas" (decisões registradas em FR-022 a FR-024).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Cards de instância com status legível (Priority: P1)

O operador abre a tela Instâncias e entende em poucos segundos o estado de cada perfil: se está
parado, iniciando, ativo, reiniciando, em erro ou encerrando; em qual porta e com qual modelo; há
quanto tempo está ativo. Ele aciona as ações do card (Ativar/Parar, Shell, Editar, Copiar URL,
Testar) sem ambiguidade sobre qual ação é a principal.

**Why this priority**: a tela Instâncias é o centro de uso do produto e concentra o estado mais
crítico (VRAM, portas, falhas). Uma leitura rápida do status evita erros de operação.

**Independent Test**: exibir um perfil parado e um perfil ativo lado a lado e verificar que cada
status, porta, modelo, tempo ativo e ação principal é identificado sem ler textos detalhados.

**Acceptance Scenarios**:

1. **Given** um perfil parado, **When** a tela Instâncias é exibida, **Then** o card mostra status
   "Parado" com indicador cinza, porta, modelo (.gguf) com argumentos principais, tempo ativo
   `00:00:00` e botão primário "Ativar".
2. **Given** um perfil ativo, **When** o card é exibido, **Then** o indicador é verde, o tempo ativo
   no formato `HH:MM:SS` é atualizado a cada segundo, a data/hora de ativação é visível e o botão
   primário passa a ser "Parar".
3. **Given** um perfil em "iniciando", "reiniciando (tentativa N de 5)" ou "erro", **When** o card
   é exibido, **Then** a cor semântica correspondente (amarelo ou vermelho) é acompanhada de rótulo
   textual, de modo que o estado não dependa apenas de cor.
4. **Given** um perfil com nome longo ou nome de modelo longo, **When** o card é exibido, **Then** o
   texto é truncado ou quebrado sem sobrepor os controles e o nome completo fica acessível.

---

### User Story 2 - Painel de recursos de GPU e sistema (Priority: P2)

O operador vê, em um painel dedicado, a VRAM usada e total, a VRAM livre real e a reserva mínima de
contexto, para decidir se uma ativação GPU cabe antes de tentá-la. Ele também vê RAM e CPU do
sistema.

**Why this priority**: a guarda de VRAM é regra central do produto (Princípio II); tornar seu
resultado visível melhora a confiança na decisão de ativação, mas o comportamento já existe.

**Independent Test**: simular três leituras de VRAM (folga suficiente, folga insuficiente, leitura
indisponível) e verificar que o painel exibe o estado correspondente sem ambiguidade.

**Acceptance Scenarios**:

1. **Given** VRAM legível, **When** o painel é exibido, **Then** mostra VRAM usada/total, percentual,
   VRAM livre real e reserva mínima de contexto, com barra de uso proporcional.
2. **Given** VRAM não pode ser lida, **When** o painel é exibido, **Then** mostra estado de erro
   explícito informando que ativações GPU estão bloqueadas, sem exibir valores inventados.
3. **Given** uso de VRAM acima de um limiar definido pela interface, **When** o painel é exibido,
   **Then** a barra usa cor de atenção com rótulo textual.

---

### User Story 3 - Sistema de design com temas claro e escuro (Priority: P2)

O usuário alterna entre tema claro e escuro, e todas as telas usam o mesmo conjunto de cores,
tipografia, espaçamentos, bordas e sombras. Componentes equivalentes têm aparência idêntica em
todas as telas.

**Why this priority**: consistência reduz a carga cognitiva e evita decisões visuais ad hoc; o tema
claro é exigência da constituição.

**Independent Test**: alternar entre temas e verificar que botões, cards, campos e badges usam os
mesmos tokens em todas as telas.

**Acceptance Scenarios**:

1. **Given** o app aberto, **When** o usuário alterna o tema, **Then** toda a interface muda para o
   novo tema sem reiniciar o app.
2. **Given** um componente em estado normal, hover, foco, ativo, desabilitado, erro, carregando ou
   vazio, **When** exibido em qualquer tela, **Then** cada estado tem aparência distinta e a mesma
   em todas as telas.
3. **Given** a preferência de tema escolhida, **When** o app é fechado e reaberto, **Then** a
   preferência é mantida.

---

### User Story 4 - Acessibilidade e navegação por teclado (Priority: P2)

O usuário navega por todas as ações da tela Instâncias apenas com teclado, vê claramente o elemento
em foco e recebe anúncios de mudança de status por leitor de tela.

**Why this priority**: a constituição (Princípio VIII) exige acessibilidade WCAG 2.1 AA; é requisito
obrigatório, não opcional.

**Independent Test**: executar todas as ações de um card usando apenas Tab, Shift+Tab, Enter e Espaço
e verificar o foco visível em cada etapa.

**Acceptance Scenarios**:

1. **Given** a tela Instâncias, **When** o usuário navega com Tab, **Then** a ordem de foco segue a
   ordem visual e cada elemento interativo exibe indicador de foco visível.
2. **Given** um status de instância muda (ex.: de "iniciando" para "ativo"), **When** a mudança
   ocorre, **Then** um leitor de tela anuncia a mudança.
3. **Given** qualquer texto da interface, **When** medido em ambos os temas, **Then** o contraste é
   de no mínimo 4,5:1 para texto normal e 3:1 para texto grande e elementos não textuais.

---

### User Story 5 - Consistência nas demais telas (Priority: P3)

O usuário passa pelas telas Perfis de ativação, Terminal e logs e Configurações e encontra o mesmo
sistema visual, incluindo a tela "shell" com tipografia monoespaçada e destaque de níveis de log.

**Why this priority**: escopo confirmado pelo usuário (todas as telas, FR-022). Permanece em P3 por
depender do sistema visual definido nas histórias P1 e P2.

**Independent Test**: abrir cada tela e verificar uso dos mesmos componentes, tokens e estados da
tela Instâncias.

**Acceptance Scenarios**:

1. **Given** a tela Terminal e logs, **When** exibida, **Then** usa tipografia monoespaçada e destaca
   visualmente os níveis INFO, WARN e ERROR, legíveis nos dois temas.
2. **Given** a navegação lateral, **When** o usuário troca de tela, **Then** o item ativo fica
   destacado de forma consistente.

---

### Edge Cases

- Nenhum perfil além do padrão: o card padrão e o painel de recursos continuam exibidos sem lacunas.
- Muitos perfis (ex.: 10 ou mais): cards se reorganizam em grade com rolagem, sem sobreposição.
- Janela redimensionada até a largura mínima: todos os controles permanecem acessíveis; abaixo do
  mínimo, o conteúdo rola em vez de ser cortado.
- Mudança de tema do sistema operacional enquanto o app está aberto: a interface acompanha somente
  se o usuário tiver escolhido "seguir o sistema".
- Preferência de redução de movimento ativa no sistema: transições não funcionais são desativadas.
- Status "Offline" (verificação de saúde sem resposta) versus "Parado" (processo não iniciado): os
  dois estados são distinguíveis por rótulo e cor.
- Estado "encerrando": botões de ação do card ficam desabilitados e o status é visível.
- Ausência de GPU dedicada detectável: o painel de recursos informa o estado em vez de mostrar valores
  zerados.
- Valores de métrica indisponíveis (ex.: velocidade sem dados): exibem "—", nunca valores estimados.
- Texto de idioma diferente do português em nomes de perfis: não quebra o layout.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A tela Instâncias MUST exibir, em cada card, nome do perfil, indicador de status com cor
  semântica e rótulo textual, porta, modelo, tempo ativo e data/hora de ativação.
- **FR-002**: O tempo ativo MUST ser exibido no formato `HH:MM:SS` e atualizado a cada segundo
  enquanto a instância estiver ativa; permanece `00:00:00` quando parada.
- **FR-003**: Cada card MUST oferecer as ações Ativar/Parar, Shell, Editar, Copiar URL e Testar.
- **FR-004**: O botão primário do card MUST refletir o estado atual (Ativar quando parada; Parar
  quando ativa; desabilitado durante "encerrando").
- **FR-005**: Status MUST ser comunicado por texto e não apenas por cor.
- **FR-006**: O cabeçalho MUST exibir a contagem de instâncias ativas e paradas e as ações Atualizar e
  Configurar / Novo perfil.
- **FR-007**: O painel de recursos MUST exibir VRAM usada/total com percentual, VRAM livre real,
  reserva mínima de contexto (2 GB), RAM do sistema e CPU; quando a VRAM não puder ser lida, MUST
  exibir estado de erro explícito sem valores inventados.
- **FR-008**: O sistema MUST oferecer tema claro e tema escuro derivados do mesmo conjunto de tokens
  de design (cores, tipografia, espaçamento, bordas, sombras).
- **FR-009**: A preferência de tema MUST ser persistida localmente entre sessões.
- **FR-010**: Todo componente interativo MUST ter estados visuais distintos para normal, hover, foco,
  ativo, desabilitado, erro, carregando e vazio, com aparência idêntica em todas as telas.
- **FR-011**: Textos MUST atingir contraste mínimo de 4,5:1 (texto normal) e 3:1 (texto grande e
  elementos não textuais) nos dois temas.
- **FR-012**: Todos os controles MUST ser operáveis por teclado, com ordem de foco lógica e indicador
  de foco visível.
- **FR-013**: Todos os controles MUST ter rótulo acessível, e mudanças de status MUST ser anunciadas a
  leitores de tela.
- **FR-014**: O layout MUST se adaptar ao redimensionamento da janela sem sobreposição nem corte de
  conteúdo, respeitando uma largura mínima de janela.
- **FR-015**: A tela "shell" e a tela Terminal e logs MUST usar tipografia monoespaçada e destacar os
  níveis INFO, WARN e ERROR de forma legível nos dois temas.
- **FR-016**: Os ícones MUST pertencer a um único conjunto visual consistente e MUST ter significado
  claro sem depender exclusivamente de cor.
- **FR-017**: Animações MUST ter função de feedback (transição de status, carregamento) e MUST ser
  desativadas quando o sistema solicitar redução de movimento.
- **FR-018**: A navegação lateral MUST manter as quatro seções existentes (Instâncias, Perfis de
  ativação, Terminal e logs, Configurações), com item ativo destacado.
- **FR-019**: O redesign MUST alterar somente a apresentação: nenhuma regra de ativação, validação,
  guarda de VRAM, reinício automático, porta ou classificação de erro pode mudar de comportamento.
- **FR-020**: Todos os textos da interface MUST permanecer em português (PT-BR).
- **FR-021**: Métricas sem dado disponível (ex.: velocidade) MUST ser exibidas como "—".

*Decisões de escopo registradas pelo usuário:*

- **FR-022**: O escopo visual MUST abranger as quatro telas: Instâncias, Perfis de ativação, Terminal e
  logs e Configurações.
- **FR-023**: A reprodução visual MUST usar o PNG de referência como inspiração de linguagem visual,
  podendo ajustar cores para atender o contraste WCAG AA e o tema claro.
- **FR-024**: O elemento "Cluster" (rodapé da barra lateral) MUST ser removido, e o "Pool de portas"
  (painel inferior) MUST ser mantido com nome claro que descreva as portas em uso.

### Key Entities *(include if feature involves data)*

- **Instância**: execução de um perfil; possui status, porta, modelo, instante de ativação e tempo
  ativo. Dados vêm do comportamento existente, não são criados por este redesign.
- **Perfil de ativação**: configuração nomeada (padrão ou customizada) que origina uma instância.
- **Recursos do sistema**: VRAM (usada, total, livre real), reserva mínima de contexto, RAM e CPU.
- **Tema**: conjunto de tokens de design (cores, tipografia, espaçamento, bordas, sombras) em modo
  claro ou escuro.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Em teste com 5 usuários, 90% identificam corretamente o status de cada instância
  (ativa, parada, iniciando, erro) em até 3 segundos, sem ler textos detalhados.
- **SC-002**: 100% dos textos e controles atendem o contraste mínimo em ambos os temas, verificado por
  auditoria automatizada seguida de revisão manual.
- **SC-003**: 100% das ações dos cards da tela Instâncias são executáveis apenas pelo teclado.
- **SC-004**: 0 regressões funcionais: todos os cenários de ativação, parada, reinício, guarda de VRAM
  e classificação de erros continuam passando após o redesign.
- **SC-005**: Nenhum conteúdo cortado ou sobreposto nas larguras mínima, intermediária e tela cheia.
- **SC-006**: O usuário alterna entre tema claro e escuro em uma única ação.
- **SC-007**: Em comparação lado a lado com a interface atual, 80% dos revisores avaliam a nova como
  mais clara e consistente.

## Assumptions

- O PNG em `assets/` é a referência de linguagem visual, hierarquia e composição, usado como inspiração
  (FR-023), não como cópia pixel a pixel.
- O redesign é apenas de apresentação; as regras dos Princípios I–VII da constituição permanecem
  inalteradas.
- O tema escuro do PNG é o padrão inicial; o tema claro é derivado dos mesmos tokens.
- Velocidade (tokens/s) só é exibida quando houver dado real de telemetria local; caso contrário,
  "—" (FR-021).
- "Offline" indica ausência de resposta à verificação de saúde; "Parado" indica processo não iniciado.
- Os dados exibidos já são fornecidos pelo backend existente; o redesign não cria novas fontes de dado.
- A aplicação continua restrita a Windows 10/11 x64 e a uma janela principal com bandeja do sistema.
- A barra de título personalizada do mockup é opcional e será decidida no plano, desde que os controles
  de janela permaneçam acessíveis.

## Dependências

- Constituição v2.2.0: Princípio VIII (design system, acessibilidade, estados, ícones), Princípio II
  (guarda de VRAM, estados de instância), Princípio IV (tela shell, tempo ativo) e Princípio VI
  (bandeja e janela).
