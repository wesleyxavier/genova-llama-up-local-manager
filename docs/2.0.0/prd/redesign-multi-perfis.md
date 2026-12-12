# PRD: redesign e multi-perfis do Llama Server Manager

Dec 3, 2026 · @Wesley Xavier De Oliveira Monteiro

## 1. Contexto e problema

O app gerencia perfis do `llama-server`, mas não consegue reproduzir as configurações que deram melhor resultado no hardware de Wesley, e a interface repete informação demais. Este PRD cobre o redesign visual e a evolução do modelo de perfis para que o app reproduza por completo as configurações de referência das anotações de ajuste, que hoje vivem em scripts externos `.ps1`.

O runtime do app já não usa scripts, conforme conferido no código: `process_win.rs` sobe o `llama-server.exe` direto com vetor de argumentos, `commands.rs` abre a pasta de dados com `explorer.exe` (binário do Windows) e o webview não tem permissão de shell nem de filesystem. Os únicos `.ps1` versionados ficam em `.specify/scripts/powershell/` e são tooling do Spec Kit, fora do app. A conferência não cobriu arquivos ignorados pelo git nem `node_modules`.

**Uso real que o app precisa cobrir.** Hardware: Ryzen 9 7900X, 64 GB DDR5, RTX 3060 12 GB, `llama-server` compilado localmente com CUDA e AVX-512. Os números abaixo vêm das anotações de ajuste do próprio usuário, não de medição feita aqui.

| Perfil de referência | Porta | Onde roda | Resultado informado |
| --- | --- | --- | --- |
| Gemma 4 12B Q4\_K\_M + draft MTP Q8\_0 (com visão opcional) | 11435 | GPU, contexto 64k | cerca de 57 t/s, 9,3 GB de VRAM |
| Qwen 3.6 35B-A3B Q4\_K\_M | 11435 | Híbrido: camadas na GPU, experts MoE na CPU, 64k | cerca de 52 t/s |
| Embedding v5-nano | 11436 | CPU, em paralelo com o Principal | sem uso de VRAM |
| Julia-1 BF16 (auxiliar) | 11437 | GPU exclusiva ou CPU | a medir |

**O que falta hoje.**

| Necessidade | Situação atual |
| --- | --- |
| Modo híbrido (MoE na CPU) | Só existem GPU (`-ngl 999`) e CPU (`-ngl 0`); a regra proíbe offload parcial |
| Guarda de VRAM | Compara só o tamanho do `.gguf` com a VRAM livre; ignora KV cache, draft e mmproj, e bloquearia o Qwen 35B |
| Draft/MTP, mmproj, slots, KV cache, raciocínio, amostragem | Só como texto livre em argumentos adicionais, sem validação de arquivo nem de VRAM |
| Várias instâncias com funções diferentes | Os perfis do usuário estão todos na 11435; um perfil novo usa a próxima porta livre a partir de 8080, sem noção de função |
| Servidor iniciado fora do app | O app mostra "0 ativas" com um `llama-server` rodando; a ativação falha com mensagem genérica de porta |
| Logs | A tela congela e as linhas novas só aparecem depois de uma interação |
| Visual | Cards grandes repetem os mesmos badges (OFFLINE, PORTA, GPU TOTAL, PARADO) e ações; a tela de Perfis tem dois "Restaurar padrão" e três botões de salvar; a barra lateral ocupa largura fixa |

Os avisos do llama.cpp (linhas com prefixo `W`) também aparecem hoje em vermelho como erro, o que mascara os erros reais.

## 2. Objetivos, não-objetivos e métricas

O sucesso é dispensar scripts externos: qualquer configuração dos perfis de referência sobe pelo app, com a interface mais limpa que a atual.

**Objetivos**

1. Reproduzir por campos dedicados tudo que os scripts validados fazem (Gemma com MTP e Qwen híbrido), sem texto livre.
2. Rodar instâncias simultâneas por função (Principal, Embedding, Auxiliar), cada uma na sua porta.
3. Oferecer três modos de processamento equivalentes: GPU, CPU e Híbrido. O bloqueio atual entre GPU e CPU deixa de existir.
4. Estimar VRAM e RAM de forma realista antes do spawn: modelo, draft, mmproj e KV cache.
5. Trocar a barra lateral por menu superior responsivo e reduzir a poluição visual de cada tela.
6. Corrigir a tela de logs que congela.

**Não-objetivos**

- Conjuntos de perfis ("Dia a dia", "Pesado") com um clique: segunda etapa.
- Baixar ou catalogar modelos; suporte a mais de uma GPU (a leitura NVML segue na GPU índice 0).
- Telemetria externa, scripts em runtime ou shell: seguem proibidos.
- Corrigir as pendências conhecidas da bandeja e do Job Object, exceto as que este PRD toca (atualização automática da bandeja e alerta `vram_blocked`).

**Métricas de sucesso (metas propostas)**

| Métrica | Meta |
| --- | --- |
| Flags dos dois scripts validados cobertos por campos dedicados | 100%, sem depender de argumentos adicionais |
| Passos para ativar um perfil existente | Até 2 cliques a partir da tela Instâncias |
| Erro da estimativa de VRAM contra o medido | Até 1 GB (referência: Gemma com 9,3 GB) |
| Logs sob rajada de saída | Interface sem congelar e linhas novas visíveis sem interação |
| Linhas de aviso do llama.cpp mostradas como erro | Zero |

## 3. Usuário e cenários de uso

O usuário é um único desenvolvedor que roda modelos locais e aponta Cline, Roo Code ou OpenCode para `127.0.0.1`. Ele troca de modelo conforme a tarefa e quer subir tudo pelo app, sem abrir terminal.

| Cenário | Perfis ativos | Onde roda |
| --- | --- | --- |
| Dia a dia no IDE | Gemma 4 + MTP + visão (11435) e Embedding (11436) | Gemma na GPU, embedding na CPU |
| Tarefa pesada | Qwen 3.6 35B híbrido (11435) e Embedding (11436) | Qwen em GPU + RAM, embedding na CPU |
| Triagem com modelo auxiliar | Julia-1 (11437), com o Principal parado | GPU exclusiva, ou CPU em paralelo ao Principal |
| Porta já ocupada | Qualquer perfil na 11435 com um `llama-server` iniciado fora do app | O app explica quem ocupa a porta e não ativa |
| Trocar de modelo | Parar o Principal atual e ativar outro | Até 2 cliques na tela Instâncias |

Dois pontos de atenção vêm das anotações do usuário e precisam ser medidos antes de virar promessa. Com o Qwen híbrido, os experts MoE rodam na CPU e dependem da banda da DDR5, então indexar embeddings ao mesmo tempo pode reduzir os cerca de 52 t/s. E o Julia-1 em BF16 na CPU tende a ser mais lento do que o esperado, porque a build desativou `GGML_AVX512_BF16`.

## 4. Design e navegação

O app passa a ter um menu superior com quatro destinos. A barra de VRAM, que o usuário aprovou no mockup, vira o cabeçalho da tela Instâncias. A regra geral é quieta por padrão: informação de estado só aparece quando muda o que o usuário pode fazer.

**Navegação e responsividade**

- Menu superior com marca, quatro abas (Instâncias, Perfis, Logs, Configurações) e um chip de VRAM sempre visível, dentro da barra de título própria: uma faixa só, com os controles de janela à direita e o selo DAEMON ATIVO ou PRONTO. A troca de tela segue por signal (`InstancesStore.activeTab`), sem rotas.
- Em largura estreita (abaixo de cerca de 720 px) as abas colapsam em um botão de menu, os grupos de campos empilham em uma coluna e as linhas da lista quebram em duas linhas.
- O estado nunca depende só de cor: ponto cheio e vazio, mais texto.

**Tela Instâncias**

- Cabeçalho com a barra de VRAM da GPU, dividida em sistema e instâncias do app, e a linha de RAM.
- Lista de linhas (no lugar de cards grandes), em ordem Principal, Embedding, Auxiliar. Cada linha mostra nome, `host:porta`, contexto, chips de função e modo, e, se ativa, t/s e tempo ativo.
- Ação primária única por linha (Ativar ou Parar). Reiniciar e Limpar KV Cache aparecem só quando a instância está ativa, ao lado de Parar. Shell, Editar, Copiar URL, Testar e Duplicar ficam no menu da linha.
- Badge de bloqueio só quando impede a ativação: porta em uso (por outra instância do app ou por processo externo), faltam X GB de VRAM, RAM insuficiente, arquivo ausente.

**Tela Perfis**

- Seletor de perfil com Duplicar e Novo perfil, para suportar muitos perfis sem lista lateral fixa.
- Editor em seções: Identificação (nome, função, porta), Onde roda (GPU, CPU ou Híbrido), Arquivos (modelo, draft, mmproj), Contexto e memória, Geração, e Avançado recolhido (argumentos extras e linha de comando).
- Estimativa de VRAM do perfil, com barra, antes de salvar.
- Salvar é a ação primária; Salvar e ativar é secundária; Restaurar padrão aparece uma vez só, no menu.
- Em Embedding, os campos de geração somem e entram pooling e batch.

**Tela Logs**

- Mantém abas por instância, modo split e visão unificada, exportar `.log` e limpar. Filtros numa linha só: busca, nível, stdout, stderr e timestamps.
- Segue o fim ao vivo. Ao rolar para cima, pausa e mostra "N linhas novas" com o botão Voltar ao vivo.
- Linhas `W` são avisos, linhas `E` são erros; o resto é info.

**Tela Configurações**

- Executável global do `llama-server`, reserva mínima de VRAM, timeout de inicialização, bandeja, iniciar com o Windows, retenção de logs e backup.
- O aviso sobre o Job Object deixa de prometer "zero processos órfãos" enquanto as pendências 2 a 4 do AGENTS.md existirem.

## 5. Requisitos funcionais

Cada requisito tem um critério de aceite verificável. Os nomes de flags seguem a build local do `llama.cpp` descrita nas anotações do usuário e podem variar entre versões.

| ID | Requisito | Critério de aceite |
| --- | --- | --- |
| RF-01 | Cada perfil tem uma função: Principal, Embedding ou Auxiliar. A porta padrão por função é 11435, 11436 e 11437, editável. | Criar um perfil Embedding preenche a porta 11436 e troca os campos do editor |
| RF-02 | Três modos: GPU (`-ngl 999`), CPU (`-ngl 0`) e Híbrido (`-ngl 999` com experts MoE na CPU e cache MoE em MiB). Nenhum modo bloqueia outro. | O perfil Qwen híbrido gera os mesmos argumentos do script validado |
| RF-03 | Arquivos do perfil: modelo, draft opcional (com `-ngld`, `--spec-type`, `--spec-draft-n-max`) e mmproj opcional (com opção de processar na CPU). | Arquivo inexistente bloqueia a ativação e aponta qual campo falhou |
| RF-04 | Contexto e memória: contexto, slots (`--parallel`), ajuste automático (`--fit`), flash attention e tipo de KV cache separado para K e V (f16, bf16, q8\_0, q4\_0). | Gemma com 64k, 1 slot e q8\_0 nos dois caches gera os argumentos do script |
| RF-05 | Geração: orçamento de raciocínio, preservar raciocínio, temperatura, top-p, top-k, threads, `--jinja` e modo de carga. | Cada campo aparece na linha de comando do preview |
| RF-06 | Embedding: `--embedding`, pooling, batch e ubatch, com dica para seguir o model card do modelo. | O perfil v5-nano sobe na 11436 em CPU e responde em `/v1/embeddings` |
| RF-07 | Várias instâncias ativas ao mesmo tempo, desde que usem portas diferentes. | Ativar Embedding com o Gemma ativo funciona; dois perfis na mesma porta, não |
| RF-08 | Guarda de VRAM v2: estimativa = modelo + draft + mmproj (se na GPU) + KV cache (contexto, slots e tipo) + margem, contra a VRAM livre menos a reserva mínima (2 GiB). Falha de leitura NVML continua bloqueando GPU e Híbrido. | Estimativa do Gemma até 1 GB do medido (9,3 GB); bloqueio mostra quanto falta |
| RF-09 | Guarda de RAM para CPU e Híbrido: pesos que ficam na RAM cabem na RAM livre. | CPU com modelo maior que a RAM livre bloqueia com mensagem específica |
| RF-10 | Porta ocupada por processo externo: identificar PID e nome e exibir "Porta 11435 em uso por outro processo". O app não encerra processos que não são dele. | Com um `llama-server` externo na 11435, Ativar fica bloqueado com essa mensagem |
| RF-11 | Barra de VRAM e linha de RAM na tela Instâncias, com divisão por instância, atualizadas a cada 5 s. | A barra soma ao valor lido do NVML |
| RF-12 | Preview da linha de comando como vetor de argumentos, sem shell, refletindo todos os campos. | O preview é idêntico ao vetor passado ao spawn |
| RF-13 | Executável global em Configurações; um perfil pode sobrescrever o caminho. | Trocar o caminho global afeta todos os perfis sem sobrescrita |
| RF-14 | Logs em lotes por quadro, buffer circular com limite, lista virtualizada, pausa ao rolar com contador e Voltar ao vivo. Prefixo `W` é aviso, `E` é erro. | Com rajada de saída a tela não congela; avisos não aparecem em vermelho |
| RF-15 | Alerta `vram_blocked` passa a ser emitido pelo backend quando a guarda bloqueia (hoje nenhum ponto o emite). | A tela Instâncias e a bandeja recebem o alerta no bloqueio |
| RF-16 | Perfil `default` não pode ser excluído; perfil com instância ocupada não pode ser editado nem excluído (invariantes mantidos). | Testes existentes continuam passando |

## 6. Modelo de dados e contrato IPC

O formato persistido do `Profile` muda, então a entrega exige migração de schema, atualização dos tipos nos dois lados e do contrato `contracts/tauri-ipc.md`.

**Campos novos do `Profile`** (nomes em inglês, JSON em `snake_case`; os nomes finais saem do `plan.md`)

| Campo | Tipo | Flag do llama-server |
| --- | --- | --- |
| `role` | principal, embedding, auxiliary | (só do app) |
| `mode` | gpu, cpu, hybrid | `-ngl`, `--cpu-moe` / `-cmoe` |
| `moe_cache_mib` | número opcional | `--moe-cache-mib` |
| `draft_model_path`, `draft_ngl`, `spec_type`, `spec_draft_n_max` | opcionais | `--model-draft`, `-ngld`, `--spec-type`, `--spec-draft-n-max` |
| `mmproj_path`, `mmproj_cpu` | opcional, booleano | `--mmproj`, `--no-mmproj-offload` |
| `parallel`, `fit` | número, booleano | `--parallel`, `--fit` |
| `cache_type_k`, `cache_type_v` | enum | `--cache-type-k`, `--cache-type-v` |
| `reasoning_budget`, `reasoning_preserve` | número, booleano | `--reasoning-budget`, `--no-reasoning-preserve` |
| `temp`, `top_p`, `top_k`, `jinja`, `load_mode` | opcionais | `--temp`, `--top-p`, `--top-k`, `--jinja`, `--load-mode` |
| `pooling`, `batch`, `ubatch` | opcionais (Embedding) | `--embedding`, `--pooling`, `-b`, `-ub` |

Já existem e permanecem: contexto, threads, flash attention, host, porta e argumentos extras. Em `AppSettings` entra o executável global do `llama-server`.

**Migração**

- `CURRENT_SCHEMA_VERSION` sobe uma versão e `migrate_config_json` ganha um teste de migração.
- Todas as flags acima entram em `RESERVED_FLAGS`. Por isso a migração precisa converter, dos argumentos extras existentes, as flags reconhecidas para os campos novos. Exemplo real: `--cache-type-k q8_0 --cache-type-v q8_0` no perfil padrão vira `cache_type_k` e `cache_type_v`.
- Perfis antigos recebem `role = principal`; `mode` deriva do `-ngl` atual (999 para GPU, 0 para CPU).
- Se todos os perfis usam o mesmo executável, ele sobe para a configuração global; senão, cada perfil mantém a sobrescrita.
- A escrita continua via `atomic_write_bytes`, e o `config.json.bak` preserva o arquivo anterior.

**Mudanças de IPC**

| Item | Mudança |
| --- | --- |
| Tipo `Profile` em `types/ipc.ts` | Espelha os campos novos |
| Novo comando de estimativa | Recebe um perfil (salvo ou em edição) e devolve o detalhamento de VRAM e RAM e se cabe |
| Novo comando de dono da porta | Devolve PID e nome do processo que ocupa uma porta |
| Evento `vram:updated` | Passa a trazer o detalhamento por instância e a RAM |
| `ApiErrorCode` | Novos códigos para porta ocupada por processo externo, VRAM insuficiente (com o quanto falta) e RAM insuficiente |
| Evento `alert:triggered` | Passa a emitir `vram_blocked` |
| Novo comando, se necessário | Registrar também em `generate_handler!` em `lib.rs` |

Novas dependências externas entram como traits injetadas no `InstanceManager` (por exemplo, leitura de RAM e dono de porta), como já é feito com `VramProvider`, `PortChecker` e `HealthProbe`, para que os testes as substituam.

## 7. Requisitos não funcionais, invariantes e constitution

A mudança mantém todos os invariantes do projeto, exceto dois que a constitution precisa emendar: o modo de processamento e a fórmula da guarda de VRAM.

**Invariantes preservados**

- Spawn direto do executável com lista de argumentos; sem shell e sem `.ps1` ou `.bat` em runtime.
- O webview segue sem permissão de shell ou filesystem em `capabilities/default.json`; rede só local; sem telemetria; fontes e ícones no bundle. Host fora de loopback exige `allow_network_exposure`.
- Status `active` só depois de `/health` responder 200 com `status: "ok"`.
- Guardas antes de todo spawn, inclusive no reinício: arquivos, configuração ativa duplicada, porta e memória.
- Até 5 reinícios consecutivos com backoff de 2, 4, 8, 16 e 32 s; parada manual não reinicia.
- Job Object sem `KILL_ON_JOB_CLOSE`; órfãos identificados por PID e creation time.
- Config e runtime gravados com `atomic_write_bytes`; mudança de formato com migração e teste.

**Emenda da constitution (v2.2.0, versão nova proposta: 2.3.0)**

| Regra atual | Passa a ser |
| --- | --- |
| Modo GPU usa `-ngl 999`, modo CPU usa `-ngl 0`, sem offload parcial | Três modos: GPU, CPU e Híbrido (camadas na GPU, experts MoE na CPU). O offload parcial por número de camadas continua fora |
| Guarda de VRAM: livre menos tamanho do modelo maior ou igual à reserva | Livre menos a estimativa total (modelo, draft, mmproj e KV cache) maior ou igual à reserva, mínimo de 2 GiB |
| (não existe) | Guarda de RAM para CPU e Híbrido |

Todo `plan.md` desta mudança precisa do "Constitution Check" apontando para a emenda. A localização exata das regras dentro dos princípios fica para a leitura da constitution no início da fase 0.

**Requisitos não funcionais**

| Área | Requisito |
| --- | --- |
| Testes | TDD no backend Rust (Princípio III). Estimativa de VRAM e RAM, migração e montagem de argumentos com testes unitários; leitores de RAM e dono de porta atrás de traits substituíveis. Logs em lote com testes no Vitest |
| Verificação | `typecheck`, `lint`, `test`, `cargo test`, `cargo fmt --check`, `cargo clippy -D warnings` e `test:e2e` passando; atributos `data-testid` preservados |
| Acessibilidade (Princípio VIII) | Menu superior com `role` e navegação por teclado, foco visível, contraste adequado, estado além da cor, `aria-label` em botões só com ícone. Hoje quase não há atributos `aria-*` |
| Desempenho | Lista de logs virtualizada e buffer com limite na UI; o arquivo de log em disco não é truncado por isso |
| Tema | Claro e escuro, usando os tokens e o `ThemeService` já iniciados na worktree do redesign; cores hexadecimais literais dos templates migram para tokens |
| Idioma | Textos de UI, erros, logs e documentação em PT-BR; identificadores em inglês |

## 8. Plano de entrega, riscos e questões em aberto

A entrega segue em fases com porta de saída em cada uma. O trabalho de UI acontece na worktree `feature/001-redesign-ui-estetica`, que tem alterações sem commit e não deve ser removida nem recriada.

**Fases**

1. Governança: ler a constitution, escrever a emenda e a spec nova (`spec.md` e `plan.md` com Constitution Check). Saída: spec e emenda aprovadas.
2. Backend de perfis: novos campos, migração de schema, `RESERVED_FLAGS` e montagem de argumentos, em TDD. Saída: os perfis de referência geram argumentos idênticos aos scripts; `cargo test`, `fmt` e `clippy` verdes.
3. Guardas: estimativa de VRAM e RAM, dono da porta, alerta `vram_blocked`. Saída: estimativa do Gemma até 1 GB do medido.
4. Menu superior e tela Instâncias, sobre os tokens e o `ThemeService` da worktree. Saída: barra de VRAM e lista funcionando, responsivas.
5. Editor de Perfis e Configurações (executável global). Saída: criar os quatro perfis de referência pela interface.
6. Logs: primeiro confirmar a causa do congelamento no código, depois lotes, virtualização, pausa e classificação `W` e `E`. Saída: rajada de saída sem travar.
7. Acabamento: acessibilidade, E2E, README (caminho `src/PROJETOS/DESIGN/` desatualizado) e AGENTS.md. Saída: todos os comandos de verificação verdes.
8. Fase 2, fora do primeiro corte: conjuntos de perfis.

**Riscos**

| Risco | Mitigação |
| --- | --- |
| A estimativa de KV cache varia por arquitetura (MoE, GQA, draft) e pode bloquear indevidamente ou deixar passar | Começar com fórmula mais margem configurável e calibrar com os perfis de referência |
| Embedding na CPU disputa a banda da DDR5 com o Qwen híbrido e reduz os t/s | Medir; limitar as threads do embedding |
| Julia-1 em BF16 na CPU é lento porque a build desativou `GGML_AVX512_BF16` | Medir antes de prometer o modo CPU para esse modelo |
| Flags mudam entre versões do llama.cpp (build local) | Campos dedicados mais preview; argumentos extras continuam para flags novas |
| Pooling errado gera vetores ruins sem erro | Dica do model card no editor; sem valor padrão escondido |
| Causa do congelamento dos logs ainda não confirmada (hipótese: eventos chegam, a tela não redesenha) | Primeira tarefa da fase 6 é reproduzir e confirmar no código |
| Alterações sem commit na worktree; não há remote | Trabalhar na worktree existente; commit, push e PR só com autorização explícita |

**Questões em aberto**

- [ ] Numeração da spec nova: as duas pastas atuais usam o prefixo `001`; sugestão `002`.
- [ ] Guarda de VRAM: sempre bloquear, ou permitir "ativar mesmo assim" quando a estimativa passa por pouco?
- [ ] Ativar um Auxiliar em GPU exclusiva: o app para o Principal sozinho ou apenas bloqueia e explica?
- [ ] O executável global substitui o de cada perfil ou os dois coexistem (proposta: coexistem)?
- [ ] Em qual fase entram os conjuntos de perfis?

## 9. Baseline de funcionalidades atuais e como o redesign as trata

A descrição das funcionalidades de `master`, fornecida pelo usuário a partir da leitura do código, mostra que o redesign precisa preservar mais do que as seções 4 e 5 cobriam: ciclo de vida completo, alertas, modais, bandeja e vários controles do editor. Nada é removido; a tabela diz onde cada item fica. Alguns itens que o PRD tratava como novos já existem, como a barra de GPU, RAM e Port Pool.

| Funcionalidade atual | No redesign |
| --- | --- |
| Barra de título própria: logo, selo DAEMON ATIVO ou PRONTO, minimizar, maximizar e fechar | Mantida. O menu superior fica dentro dela, numa faixa só com marca, abas, chip de VRAM e controles de janela |
| Cartão: PID, selo REASSUMIDA, sete estados, saúde, tempo ativo, t/s, slots, TTFT, data de ativação, endpoint | A linha compacta mostra estado, porta, t/s e tempo. PID, slots, TTFT, saúde e data ficam num detalhe expansível da linha. O selo REASSUMIDA continua visível. "Ativo (CPU)" vira "Ativo" com chip de modo |
| Ativar, Parar, Reiniciar, Shell, Editar, COPIAR, TEST | Ativar ou Parar como ação principal; Reiniciar e Limpar KV Cache só com a instância ativa, ao lado de Parar; Shell, Editar, Copiar URL, Testar e Duplicar no menu da linha |
| Painel Reiniciando (Pular Backoff, Pausar e Retomar Auto-Restart) e painel Erro (Resetar e Tentar Novamente, Limpar Falha) | Mantidos como faixa dentro da linha, com as mesmas ações, que nesses estados são a ação principal |
| Alertas: estouro de contexto (Aumentar -c e Reiniciar, Limpar KV Cache, Ver Shell, Ajustar Perfil), falha permanente, execução; banner de erro de ativação | Mantidos no topo de Instâncias e Logs, e passam a incluir `vram_blocked` |
| Barra de GPU, RAM e Port Pool (GPU, driver, temperatura, VRAM livre, reserva, threads, chip por porta) | Já existe: vira o cabeçalho de Instâncias, reaproveitado, e ganha a divisão por instância. "PERFIS GPU BLOQUEADOS" sem leitura de VRAM passa a valer também para Híbrido |
| Perfis: lista, Excluir, Duplicar, Restaurar fábrica, Salvar, Salvar e Ativar Agora; nome somente leitura no perfil padrão | Seletor no lugar da lista; Excluir e Duplicar no menu do perfil; regras mantidas |
| Host, caixa "Confirmo expor este servidor na rede", validações (contexto mínimo 128, porta 1024 a 65535) | Seção Servidor no editor, com host, porta e a confirmação. Sem ela o perfil não é aceito (invariante). O mockup não tinha o host |
| Perfil novo: próxima porta livre a partir de 8080, executável copiado do primeiro perfil | Porta inicial pela função (11435, 11436, 11437) e executável vindo da configuração global |
| Logs: aba individual, split, unificada, autoscroll, Copiar, Exportar, Limpar, filtro de texto, níveis incluindo Debug, stdout, stderr, timestamps, selo LIVE, destaque de `CONTEXT_LIMIT_EXCEEDED` | Todos mantidos. O autoscroll vira o "seguir ao vivo"; os filtros ficam numa linha |
| Configurações: nada é gravado até Salvar Alterações; integração com Windows; limpar logs antigos; informações da build; backup | Mantidos. O Salvar Alterações explícito faltava no mockup; o executável global entra aqui |
| Bandeja: clique abre a janela; menu Ativar ou Parar por perfil; Encerrar Tudo e Sair | Mantida, sem agrupar por função. Menu e tooltip passam a mostrar VRAM e RAM em linhas separadas. Isso exige que a bandeja se atualize sozinha, então a pendência 1 do AGENTS.md entra em escopo |
| Modais de fechamento (Cancelar, Minimizar p/ Bandeja, Encerrar Tudo) e de instâncias remanescentes (Encerrar, Reassumir) | Mantidos sem mudança funcional; só visual |
| Atualização por eventos; VRAM a cada 5 s; tempo ativo calculado no frontend | Mantidas |

**Requisitos adicionais**

| ID | Requisito | Critério de aceite |
| --- | --- | --- |
| RF-17 | Preservar todas as funcionalidades da tabela acima, com os atributos `data-testid` | Os testes E2E existentes passam, adaptados só onde o layout mudou |
| RF-18 | Perfil novo recebe a porta padrão da função e, se ocupada, a próxima livre | Criar dois perfis Principal seguidos não repete porta |
| RF-19 | "Aumentar (-c N) e Reiniciar" ajusta o contexto do perfil e passa pelas guardas, já que mais contexto aumenta o KV cache | Aumentar o contexto além do que cabe na VRAM bloqueia com o quanto falta, sem derrubar a instância ativa |
| RF-20 | O editor mantém host, confirmação de exposição e as validações atuais de contexto e porta | Host fora de loopback sem a confirmação é recusado |

**Decisões desta rodada**

- Menu superior dentro da barra de título própria, no estilo do mockup: marca, abas e chip de VRAM numa faixa só, controles de janela à direita e as áreas livres arrastam a janela.
- Bandeja sem agrupar por função. O menu e o tooltip mostram o uso de VRAM e o de RAM em linhas separadas, para ver quando o modelo entra na RAM. Aceite: com o Qwen híbrido ativo, a RAM sobe e a VRAM fica abaixo do total, e a bandeja atualiza sozinha, sem ação do usuário.
- Reiniciar e Limpar KV Cache só aparecem quando a instância está ativa, ao lado de Parar. Nos outros estados não são exibidos.

## 10. Julia sempre ativa (Auxiliar permanente e determinístico)

O Julia-1 passa a ser um perfil Auxiliar permanente: sobe junto com o app, fica ativo sem depender do Principal e responde de forma determinística. Não conheço o modelo. O comando que o usuário roda hoje é llama-server --model C:\\LLamaModels\\Julia-1-BF16.gguf -ngl 99 --port 11436 -b 512 -c 2048 --no-warmup -fa on --parallel 1: GPU, porta 11436, contexto 2048, batch 512, sem aquecimento, flash attention e 1 slot. O tamanho em BF16 (cerca de 7 a 8 GB) vem das anotações e não foi medido.

**A restrição que decide o desenho.** Pelas anotações, o Gemma ocupa cerca de 9,3 GB dos 12 GB da RTX 3060, e o Julia em BF16 pede cerca de 7,5 GB. Os dois não cabem juntos na GPU, então "sempre ativo" e "Principal ao mesmo tempo" só coexistem se um deles sair da GPU.

| Opção | Julia | Principal | Consequência |
| --- | --- | --- | --- |
| A (Julia na CPU) | CPU, usando cerca de 7 a 8 GB da RAM de 64 GB | GPU livre (Gemma ou Qwen híbrido) | Cabe com folga. A velocidade do Julia em BF16 na CPU precisa ser medida, porque a build desativou `GGML_AVX512_BF16` |
| B | GPU, cerca de 7,5 GB | Sem GPU suficiente para o Gemma | O Principal teria de rodar em CPU ou deixar de rodar junto |

**O comando real muda três pontos.** Hoje a Julia roda na GPU (`-ngl 99`), com contexto 2048, e não na CPU como eu propunha. Com 2k de contexto o KV cache é pequeno, então o custo na VRAM é praticamente o do modelo. Nesse caso nenhum Principal de referência cabe junto: pelas anotações, o Gemma usa cerca de 9,3 GB e o Qwen híbrido até cerca de 10,8 GB.

Segundo, a porta é a 11436, a mesma que o PRD reservava ao Embedding. A porta é editável por perfil e a guarda impede dois perfis ativos na mesma porta, mas o padrão do Embedding precisa mudar. Terceiro, o comando usa `--no-warmup` e `-b 512`, que o PRD não cobria: entram o campo "Aquecimento" e o batch para qualquer função (hoje só para Embedding), e as duas flags vão para `RESERVED_FLAGS`. O app emite `-ngl 999` no modo GPU; para este modelo deve ter o mesmo efeito que `-ngl 99`, o que vale conferir.

**Requisitos**

| ID | Requisito | Critério de aceite |
| --- | --- | --- |
| RF-21 | Campo "Manter sempre ativa" no perfil (`always_on`). Ao abrir o app, e ao iniciar com o Windows se essa opção estiver ligada, o app ativa esses perfis depois das guardas | Abrir o app com o Julia marcado sobe a instância sem clique |
| RF-22 | Parar ou trocar o Principal não afeta o Auxiliar sempre ativo | Parar o Gemma e ativar o Qwen deixa o Julia ativa e com o mesmo PID |
| RF-23 | Preset "Determinístico": temperatura 0, top-k 1, `--seed` fixo, 1 slot, sem draft nem especulação e KV cache sem quantização (f16 ou bf16). O campo `seed` entra no perfil e em `RESERVED_FLAGS` | Duas execuções seguidas da mesma entrada devolvem a mesma saída |
| RF-24 | Aviso no editor: o determinismo vale para o mesmo hardware, build e configuração; trocar CPU por GPU ou o número de slots pode mudar a saída | O aviso aparece quando o preset está ativo |
| RF-25 | Processo de perfil sempre ativo que sobrou de um fechamento abrupto é reassumido automaticamente (PID e creation time), sem o modal de remanescentes | Matar o app pelo gerenciador de tarefas e reabrir mantém o mesmo PID, sem duplicar |
| RF-26 | Se uma guarda bloqueia a subida (RAM, porta ou arquivo), o app abre normalmente e mostra o alerta na linha da Julia, sem derrubar nada | Com o arquivo ausente, o app abre e o alerta aponta o campo |
| RF-27 | A linha da Julia mostra o uso de RAM, sem chip próprio, porque "sempre ativa" é o padrão e ela pode ser parada à mão; a bandeja a lista com o uso de RAM separado da VRAM | Chip e RAM visíveis na linha e na bandeja |

**Questões em aberto desta seção**

- [ ] Hoje a Julia roda na GPU (-ngl 99). Mantém assim, sabendo que o Gemma e o Qwen de referência não cabem junto, ou move para a CPU (opção A)?
- [ ] Depois de 5 falhas seguidas o app para, como hoje, ou tenta de novo em intervalo longo para perfis sempre ativos? A segunda opção muda um invariante e exige emenda da constitution.
- [ ] "Encerrar Tudo e Sair" também encerra a Julia, e o modal de fechamento a trata como as demais instâncias?
- [ ] O comando atual não define seed nem temperatura. O determinismo vem do modelo ou você ajusta algo no cliente? Se vem do modelo, o preset do RF-23 vira opcional.

* [ ] A Julia mantém a porta 11436, como hoje, ou passa à 11437, padrão do Auxiliar? Em qualquer caso o padrão do Embedding precisa mudar.

## 11. Decisões da rodada de design (substituem o que divergir acima)

- **Tema claro, visual limpo.** Fundo branco e cinza muito claro, azul-petróleo no botão principal, verde só para o estado ativo, cantos arredondados e sombras suaves. O tema escuro do primeiro desenho foi descartado. O canvas das telas está em https://claude.ai/artifact/UbjhKS1R7HZZHwUfyD9gQb.
- **"Sempre ativa" deixa de ser uma etiqueta.** O perfil tem a opção "Iniciar com o app", padrão do modelo auxiliar, e ele pode ser parado a qualquer momento. As linhas não mostram chip para isso.
- **A reserva de VRAM deixa de bloquear.** O limite continua em 2 GB livres, com tolerância configurável (padrão 500 MB, ou seja, o aviso dispara abaixo de 1,5 GB). Quando falta memória, a linha mostra "Pouca VRAM · faltam X GB" em âmbar e o botão Ativar continua disponível. Isso substitui a regra de bloqueio do guarda de VRAM (RF-15 e a seção 7); falha ao ler a VRAM também vira aviso. A decisão sobre emendar a constituição precisa refletir isso.
- **Gemma e Qwen nunca ficam ativos juntos.** Os dois usam a porta 11435. Pela interface, ativar um com o outro ativo abre um modal de confirmação ("Parar e ativar"). Pela API, a troca é direta, sem confirmação.
- **API local.** Em loopback e ativável nas Configurações. Consulta se Julia e o Principal estão ligados e também liga e troca modelos. A resposta informa qual modelo foi parado e qual subiu. Rota e porta (11440) são exemplos a decidir na spec.
- **Perfis de referência reais.** Os comandos que o usuário roda hoje: Gemma 4 12B com draft MTP (`--spec-draft-n-max 4`, contexto 131072, KV q8\_0/q8\_0, `--alias Gemma-4-12b-it`, sem `--parallel`, `--fit`, temperatura nem `--no-reasoning-preserve`) e Qwen 3.6 35B-A3B (contexto 98304, KV q8\_0/q4\_0, `-cmoe --moe-cache-mib 4864`, `--spec-draft-n-max 6`, `--temp 0.2`, `--parallel 1`, `--fit off`, `--no-reasoning-preserve`, `--alias Qwen3.6-35B-A3B-UD`).
- **Consequências para o modelo de dados.** Os campos `parallel`, `fit`, `temp`, `top_p`, `top_k` e `no_reasoning_preserve` precisam poder ficar vazios (sem a flag, vale o padrão do llama.cpp). Entra o campo novo `alias` (`--alias`). A estimativa de VRAM usa o contexto real do perfil; com 131072 o Gemma deve passar dos 9,3 GB das anotações, que eram com 64k, e isso precisa ser medido.

* **Julia com contexto de 4096.** O perfil da Julia passa de 2048 para 4096 tokens (`-c 4096`), mantendo o resto do comando atual. O contexto de 2048 citado na seção 10 fica substituído. O custo extra de KV cache é pequeno, mas a VRAM dela deve ser medida de novo.
