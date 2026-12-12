# Release Notes — Llama Server Manager v2.0.0

A versão **2.0.0** consolida o suporte nativo a múltiplas instâncias simultâneas do `llama-server`, elimina a dependência de scripts externos para modelos MoE/draft/embedding, apresenta um redesign completo em tema claro único e entrega o primeiro empacotamento local em instalador Windows `.msi`.

---

## Principais Novidades

### 1. Perfis Multi-Função e Orquestração Simultânea

- **Três funções dedicadas por perfil** com portas padrão próprias (e sugestão automática da próxima porta livre quando ocupada):
  - **`Principal`** (porta padrão `11435`): modelo principal de uso interativo. Apenas um perfil `Principal` permanece ativo por vez.
  - **`Auxiliar`** (porta padrão `11436`): modelo auxiliar de uso contínuo, com **`Iniciar com o app`** habilitado por padrão para subir automaticamente na abertura do aplicativo e ser reassumido após encerramento abrupto.
  - **`Embedding`** (porta padrão `11437`): emite `--embedding`, oculta parâmetros de geração no editor e exibe campos específicos (`--pooling`, `--batch` e `--ubatch`).
- **Execução simultânea**: `Principal`, `Auxiliar` e `Embedding` rodam em paralelo em portas distintas sem conflito.
- **Executável global**: caminho padrão do `llama-server` definido em Configurações e herdado automaticamente por todos os perfis sem sobrescrita individual.
- **Migração automática de configuração**: arquivos do schema anterior recebem backup prévio (`config.json.bak`) e migração automática de flags conhecidas para os campos dedicados.

### 2. Modo Híbrido MoE, Draft/MTP, Multimodal e Campos Opcionais Limpos

- **Modo `Híbrido MoE`**: novo modo de processamento ao lado de `GPU` (`-ngl 999`) e `Somente CPU` (`-ngl 0`), configurando offload híbrido com `-cmoe` e cache MoE em MiB (`--moe-cache-mib`).
- **Draft / MTP**: campos dedicados para modelo draft opcional (`--model-draft`, `-ngld`, `--spec-type`, `--spec-draft-n-max`).
- **Projetor Multimodal (`mmproj`)**: suporte dedicado via `--mmproj` e `--no-mmproj-offload`.
- **KV Cache K/V separado**: seleção independente para `--cache-type-k` e `--cache-type-v` (`f16`, `bf16`, `q8_0`, `q4_0`), além de contexto (`-c`), flash attention (`-fa on`), aquecimento (`--no-warmup`), `--parallel`, `--fit`, `-b` e `-ub`.
- **Campos opcionais limpos**: parâmetros não preenchidos (`parallel`, `fit`, `temp`, `top_p`, `top_k`, `seed`, entre outros) omitem suas flags do vetor final de argumentos, evitando sobrescrever padrões do modelo ou da build do `llama-server`.

### 3. Estimativa Calibrada de VRAM e Guarda de RAM

- **Estimativa em tempo real**: cálculo detalhado de VRAM e RAM no painel lateral do editor e na validação pré-spawn, considerando modelo principal, draft, `mmproj`, KV cache (contexto, slots e tipos K/V) e cache MoE.
- **Aviso não-bloqueante de VRAM**: considera reserva mínima de **2 GB** com tolerância configurável padrão de **500 MB**; abaixo do limite (ou quando a leitura NVML falhar), exibe aviso âmbar com o déficit estimado, emite alerta e mantém o botão **Ativar** habilitado.
- **Guarda bloqueante de RAM**: nos modos `Somente CPU` e `Híbrido`, valida os pesos em RAM contra a memória livre do sistema e bloqueia a ativação com mensagem clara caso a RAM livre seja insuficiente.

### 4. Identificação Win32 de Porta Ocupada e Troca Exclusiva de Principal

- **Detecção nativa Win32 de porta em uso**: quando uma porta está ocupada por processo externo ao aplicativo, a interface identifica o **PID** e o **nome do processo**, exibe `"Porta {N} em uso por outro processo"` e bloqueia a ativação sem encerrar o processo de terceiros.
- **Troca exclusiva de `Principal`**: ao ativar um novo perfil `Principal` pela interface enquanto outro está ativo, um modal de confirmação (**"Parar e ativar"**) realiza a troca sem interromper perfis `Auxiliar` ou `Embedding`. Se o novo perfil falhar na validação pré-spawn, o `Principal` ativo permanece intacto.

### 5. Redesign Visual, Logs Virtualizados, Bandeja Sincronizada e API HTTP Local

- **Tema claro único e navegação integrada**: barra de título própria unificando marca, 4 abas (`Instâncias`, `Perfis`, `Logs` com indicador `LIVE`, `Configurações`), selo `DAEMON ATIVO` / `PRONTO`, chip de VRAM, controles de janela, menu responsivo abaixo de 720 px e persistência de tamanho/posição da janela.
- **Cabeçalho de recursos e lista compacta**: barras segmentadas de VRAM e RAM mostrando o consumo do Sistema e de cada instância ativa, chips de portas ativas e linhas expansíveis com ações contextuais.
- **Logs virtualizados e classificação `W`/`E` corrigida**: renderização em lotes por quadro com lista virtualizada e buffer circular em memória (sem truncar os arquivos `.log` em disco), pausa automática ao rolar para cima (`"Pausado ao rolar · N linhas novas"` + `"Voltar ao vivo"`), avisos `W` destacados em âmbar (nunca em vermelho) e erros `E` em vermelho.
- **Bandeja do sistema sincronizada**: menu e tooltip atualizados automaticamente em toda transição de estado e leitura de memória, exibindo VRAM e RAM em linhas separadas e lista plana de perfis.
- **API HTTP local opt-in**: servidor estritamente em loopback (`127.0.0.1:11440`, porta configurável em Configurações, desativado por padrão) com os endpoints:
  - `GET /status`
  - `GET /status/{slug}`
  - `POST /start/{slug}` (realiza troca direta de `Principal` sem modal)
  - `POST /stop/{slug}`

---

## Empacotamento e Instalação Local (`.msi` Windows x64)

### Pré-requisitos de Build

- Windows 10/11 x64 com Node.js, Rust/Cargo e WiX Toolset (gerenciado pelo Tauri Bundler).
- Aplicativo 100% offline: fontes (`Plus Jakarta Sans` e `JetBrains Mono`) e ícones empacotados localmente no bundle.

### Comando de Geração do Instalador `.msi`

Na raiz do repositório (ou da worktree), execute:

```powershell
npm run tauri build -- --bundles msi
```

O instalador gerado será salvo em:

```text
src-tauri/target/release/bundle/msi/
```

Exemplo de artefato produzido: `Llama Server Manager_2.0.0_x64_en-US.msi`.
