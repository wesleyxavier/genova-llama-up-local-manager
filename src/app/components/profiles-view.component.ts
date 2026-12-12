import {
  ChangeDetectionStrategy,
  Component,
  computed,
  DestroyRef,
  effect,
  ElementRef,
  inject,
  signal,
  untracked,
  viewChild,
} from '@angular/core';
import { FormsModule } from '@angular/forms';
import { InstancesStore } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import {
  CommandPreview,
  FitMode,
  KvCacheType,
  LoadMode,
  MemoryEstimate,
  MemoryEstimateStatus,
  PoolingType,
  ProcessingMode,
  Profile,
  ProfileInput,
  ProfileRole,
} from '../types/ipc';
import { ActionButtonComponent } from '../ui/action-button.component';
import { IconComponent } from '../ui/icon.component';
import { MetricBarComponent, MetricBarSegment } from '../ui/metric-bar.component';
import { StatusPillComponent, StatusPillTone } from '../ui/status-pill.component';

const BYTES_PER_MIB = 1024 ** 2;
const BYTES_PER_GIB = 1024 ** 3;
const DEFAULT_MOE_CACHE_MIB = 4864;
const ESTIMATE_DEBOUNCE_MS = 180;

const ROLE_OPTIONS: ReadonlyArray<{
  value: ProfileRole;
  label: string;
  defaultPort: number;
  hint: string;
}> = [
  {
    value: 'principal',
    label: 'Principal',
    defaultPort: 11435,
    hint: 'Modelo principal de chat/código (máx. 1 ativo)',
  },
  {
    value: 'auxiliary',
    label: 'Auxiliar',
    defaultPort: 11436,
    hint: 'Modelo auxiliar paralelo (sobe com o app)',
  },
  {
    value: 'embedding',
    label: 'Embedding',
    defaultPort: 11437,
    hint: 'Vetorização (--embedding); oculta opções de geração',
  },
];

const MODE_OPTIONS: ReadonlyArray<{
  value: ProcessingMode;
  label: string;
  flag: string;
  testId: string;
  hint: string;
}> = [
  {
    value: 'gpu',
    label: 'GPU',
    flag: '-ngl 999',
    testId: 'mode-gpu',
    hint: 'Modelo inteiro na VRAM.',
  },
  {
    value: 'cpu_only',
    label: 'Somente CPU',
    flag: '-ngl 0',
    testId: 'mode-cpu',
    hint: 'Execução integral em RAM/CPU, sem VRAM.',
  },
  {
    value: 'hybrid',
    label: 'Híbrido (MoE)',
    flag: '-ngl 999 -cmoe',
    testId: 'mode-hybrid',
    hint: 'Camadas densas na GPU e experts MoE na RAM.',
  },
];

const KV_CACHE_OPTIONS: ReadonlyArray<{ value: KvCacheType; label: string }> = [
  { value: 'f16', label: 'f16' },
  { value: 'bf16', label: 'bf16' },
  { value: 'q8_0', label: 'q8_0' },
  { value: 'q4_0', label: 'q4_0' },
];

const FIT_OPTIONS: ReadonlyArray<{ value: FitMode; label: string }> = [
  { value: 'on', label: 'on (--fit on)' },
  { value: 'off', label: 'off (--fit off)' },
];

const LOAD_MODE_OPTIONS: ReadonlyArray<{ value: LoadMode; label: string }> = [
  { value: 'auto', label: 'auto' },
  { value: 'mmap', label: 'mmap' },
  { value: 'none', label: 'none' },
];

const POOLING_OPTIONS: ReadonlyArray<{ value: PoolingType; label: string }> = [
  { value: 'none', label: 'none' },
  { value: 'mean', label: 'mean' },
  { value: 'cls', label: 'cls' },
  { value: 'last', label: 'last' },
  { value: 'rank', label: 'rank' },
];

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return '0 MB';
  }
  if (bytes < BYTES_PER_MIB) {
    return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  }
  if (bytes < BYTES_PER_GIB) {
    return `${Math.round(bytes / BYTES_PER_MIB)} MB`;
  }
  return `${(bytes / BYTES_PER_GIB).toFixed(1).replace('.', ',')} GB`;
}

function trimToNull(value: string): string | null {
  const trimmed = value.trim();
  return trimmed.length > 0 ? trimmed : null;
}

function parseOptionalInt(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  const parsed = Number(trimmed);
  return Number.isFinite(parsed) ? Math.trunc(parsed) : null;
}

function parseOptionalFloat(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  const parsed = Number(trimmed.replace(',', '.'));
  return Number.isFinite(parsed) ? parsed : null;
}

function roleDisplayLabel(role: ProfileRole): string {
  switch (role) {
    case 'auxiliary':
      return 'Auxiliar';
    case 'embedding':
      return 'Embedding';
    default:
      return 'Principal';
  }
}

/**
 * Tela de configuração de perfis v2.0.0:
 * seletor superior, seções temáticas, estimativa de memória em tempo real e linha de comando.
 */
@Component({
  selector: 'app-profiles-view',
  standalone: true,
  imports: [
    FormsModule,
    ActionButtonComponent,
    IconComponent,
    MetricBarComponent,
    StatusPillComponent,
  ],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    class: 'block w-full',
    '(document:keydown.escape)': 'onDocumentEscape()',
    '(document:click)': 'onDocumentClick($event)',
  },
  template: `
    <div
      class="flex flex-col gap-5 max-w-[1216px] w-full mx-auto"
      data-testid="profiles-view"
    >
      <!-- Cabeçalho e Seletor Superior -->
      <header class="flex flex-wrap items-center justify-between gap-4">
        <div class="flex flex-col gap-0.5 min-w-0">
          <h1 class="m-0 text-[22px] font-semibold tracking-tight text-[var(--lsm-ink-primary)]">
            Perfis
          </h1>
          <p class="m-0 text-[13px] text-[var(--lsm-ink-secondary)]">
            Configure função, modo de memória, arquivos e parâmetros de execução.
          </p>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <div class="flex items-center gap-2 min-w-[230px]">
            <label for="profiles-selector" class="sr-only">Perfil selecionado</label>
            <select
              id="profiles-selector"
              data-testid="profile-selector"
              [ngModel]="selectorValue()"
              (ngModelChange)="onSelectorChanged($event)"
              class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] text-[13px] font-medium text-[var(--lsm-ink-primary)] cursor-pointer max-w-[300px]"
            >
              @if (creatingNew()) {
                <option value="__new__">Novo perfil (não salvo)</option>
              }
              @for (p of store.profiles(); track p.id) {
                <option [value]="p.id">
                  {{ p.name }} — {{ roleLabel(p.role) }} (:{{ p.port }})
                </option>
              }
            </select>
          </div>

          <lsm-action-button
            variant="secondary"
            icon="content_copy"
            testId="btn-duplicate-profile"
            [disabled]="creatingNew() || !selectedProfile() || saving()"
            (pressed)="duplicateCurrent()"
          >
            Duplicar
          </lsm-action-button>

          <lsm-action-button
            variant="secondary"
            icon="add"
            testId="btn-new-profile"
            [disabled]="saving()"
            (pressed)="startCreate()"
          >
            Novo perfil
          </lsm-action-button>

          <!-- Menu ... -->
          <div #menuWrapper class="relative">
            <button
              type="button"
              data-testid="btn-profile-menu"
              aria-label="Mais ações do perfil"
              aria-haspopup="menu"
              [attr.aria-expanded]="menuOpen()"
              [attr.aria-controls]="menuOpen() ? 'profiles-overflow-menu' : null"
              (click)="toggleMenu()"
              class="inline-flex items-center justify-center w-[var(--lsm-control-height)] min-h-[var(--lsm-control-height)] rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] text-[var(--lsm-ink-primary)] hover:bg-[var(--lsm-surface-subtle)] transition-colors cursor-pointer"
            >
              <lsm-icon name="more_vert" [size]="18" />
            </button>

            @if (menuOpen()) {
              <div
                id="profiles-overflow-menu"
                role="menu"
                aria-label="Ações adicionais de perfil"
                class="absolute right-0 mt-1.5 w-52 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] shadow-[var(--lsm-shadow-card)] py-1 z-30"
              >
                <button
                  type="button"
                  role="menuitem"
                  data-testid="btn-restore-default"
                  [disabled]="saving() || isDefaultInstanceBusy()"
                  (click)="restoreDefault()"
                  class="w-full px-3.5 py-2 text-left text-[13px] text-[var(--lsm-ink-primary)] hover:bg-[var(--lsm-surface-subtle)] disabled:opacity-50 disabled:cursor-not-allowed inline-flex items-center gap-2 cursor-pointer"
                >
                  <lsm-icon name="restart_alt" [size]="17" />
                  <span>Restaurar padrão</span>
                </button>
              </div>
            }
          </div>
        </div>
      </header>

      @if (store.actionError(); as err) {
        <div
          role="alert"
          class="px-4 py-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-status-error-bg)] border border-[var(--lsm-status-error-border)] text-[13px] text-[var(--lsm-status-error)]"
        >
          <strong>{{ err.field ?? err.code }}:</strong> {{ err.message }}
        </div>
      }

      @if (!creatingNew() && isSelectedInstanceBusy()) {
        <div
          role="status"
          class="px-4 py-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-status-warn-bg)] border border-[var(--lsm-status-warn-border)] text-[13px] text-[var(--lsm-status-warn)] flex items-center gap-2"
        >
          <lsm-icon name="info" [size]="18" />
          <span>
            Esta instância está ativa ou em transição. Pare-a na aba Instâncias antes de salvar alterações ou excluir o perfil.
          </span>
        </div>
      }

      <!-- Layout Editor + Painel Sticky -->
      <div
        class="grid grid-cols-1 lg:grid-cols-[minmax(0,1fr)_360px] gap-5 items-start"
        data-testid="profile-editor"
      >
        <!-- Coluna Esquerda: Seções -->
        <div class="flex flex-col gap-4 min-w-0">
          <!-- 1. Identificação -->
          <section
            aria-labelledby="section-identificacao"
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-4"
          >
            <div class="flex flex-wrap items-center justify-between gap-2">
              <h2
                id="section-identificacao"
                class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]"
              >
                Identificação
              </h2>
              @if (isDefaultProfile()) {
                <lsm-status-pill label="Perfil padrão" tone="primary" />
              } @else if (creatingNew()) {
                <lsm-status-pill label="Novo perfil" tone="neutral" />
              }
            </div>

            <div class="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
              <div class="flex flex-col gap-1.5">
                <label
                  for="profile-name"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Nome do perfil
                </label>
                <input
                  id="profile-name"
                  type="text"
                  [ngModel]="name()"
                  (ngModelChange)="name.set($event)"
                  [readonly]="isDefaultProfile()"
                  data-testid="input-profile-name"
                  placeholder="Ex.: Qwen Coder"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)] read-only:bg-[var(--lsm-surface-subtle)] read-only:text-[var(--lsm-ink-tertiary)]"
                />
                @if (isDefaultProfile()) {
                  <span class="text-[11px] text-[var(--lsm-ink-secondary)]">
                    O nome do perfil padrão é fixo.
                  </span>
                }
              </div>

              <div class="flex flex-col gap-1.5">
                <label
                  for="profile-port"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Porta (--port, 1024 a 65535)
                </label>
                <div class="flex items-center gap-2">
                  <input
                    id="profile-port"
                    type="number"
                    min="1024"
                    max="65535"
                    [ngModel]="port()"
                    (ngModelChange)="onPortInput($event)"
                    data-testid="input-port"
                    class="flex-1 min-w-0 min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
                  />
                  <lsm-action-button
                    variant="secondary"
                    testId="btn-suggest-port"
                    (pressed)="suggestPortForCurrentRole()"
                  >
                    Sugerir
                  </lsm-action-button>
                </div>
                <span class="text-[11px] text-[var(--lsm-ink-secondary)]">
                  Sugestão por função: Principal 11435 · Auxiliar 11436 · Embedding 11437
                </span>
              </div>

              <div class="flex flex-col gap-1.5">
                <label
                  for="profile-slug"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Slug para API local (opcional)
                </label>
                <input
                  id="profile-slug"
                  type="text"
                  [ngModel]="slug()"
                  (ngModelChange)="slug.set($event)"
                  data-testid="input-profile-slug"
                  placeholder="Gerado automaticamente do nome"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                />
              </div>

              <div class="flex flex-col gap-1.5">
                <label
                  for="profile-alias"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Alias do modelo (--alias, opcional)
                </label>
                <input
                  id="profile-alias"
                  type="text"
                  [ngModel]="alias()"
                  (ngModelChange)="alias.set($event); scheduleRefresh()"
                  data-testid="input-profile-alias"
                  placeholder="Ex.: gemma-local"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                />
              </div>
            </div>

            <!-- Função -->
            <div class="flex flex-col gap-1.5">
              <span id="role-group-label" class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]">
                Função do perfil
              </span>
              <div
                role="radiogroup"
                aria-labelledby="role-group-label"
                class="grid grid-cols-1 sm:grid-cols-3 gap-2.5"
              >
                @for (opt of roleOptions; track opt.value) {
                  <button
                    type="button"
                    role="radio"
                    [attr.aria-checked]="role() === opt.value"
                    [attr.data-testid]="'role-' + opt.value"
                    (click)="onRoleChanged(opt.value)"
                    class="p-3 rounded-[var(--lsm-radius-control)] border text-left transition-colors cursor-pointer"
                    [class]="
                      role() === opt.value
                        ? 'bg-[var(--lsm-surface-subtle)] border-[var(--lsm-primary)] text-[var(--lsm-ink-primary)]'
                        : 'bg-[var(--lsm-surface)] border-[var(--lsm-border-control)] text-[var(--lsm-ink-secondary)] hover:bg-[var(--lsm-surface-subtle)]'
                    "
                  >
                    <div class="flex items-center justify-between gap-2">
                      <span class="text-[13px] font-semibold text-[var(--lsm-ink-primary)]">
                        {{ opt.label }}
                      </span>
                      <span class="font-mono-tabular text-[11px] text-[var(--lsm-primary)]">
                        :{{ opt.defaultPort }}
                      </span>
                    </div>
                    <p class="m-0 mt-1 text-[11px] leading-snug text-[var(--lsm-ink-secondary)]">
                      {{ opt.hint }}
                    </p>
                  </button>
                }
              </div>
            </div>

            <!-- Iniciar com o app -->
            <label
              class="flex items-start gap-3 p-2.5 rounded-[var(--lsm-radius-control)] hover:bg-[var(--lsm-surface-subtle)] transition-colors cursor-pointer"
            >
              <input
                type="checkbox"
                [ngModel]="startWithApp()"
                (ngModelChange)="onStartWithAppToggle($event)"
                data-testid="toggle-start-with-app"
                class="mt-0.5 w-4 h-4 shrink-0 accent-[var(--lsm-primary)] cursor-pointer"
              />
              <span class="flex flex-col gap-0.5">
                <span class="text-[13px] font-medium text-[var(--lsm-ink-primary)]">
                  Iniciar com o app
                </span>
                <span class="text-[12px] text-[var(--lsm-ink-secondary)]">
                  Ativa automaticamente ao abrir o Llama Manager e é reassumido sem modal se ficar remanescente.
                </span>
              </span>
            </label>
          </section>

          <!-- 2. Onde roda -->
          <section
            aria-labelledby="section-onde-roda"
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-4"
          >
            <h2
              id="section-onde-roda"
              class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]"
            >
              Onde roda
            </h2>

            <div
              role="radiogroup"
              aria-labelledby="section-onde-roda"
              class="grid grid-cols-1 sm:grid-cols-3 gap-2.5"
            >
              @for (opt of modeOptions; track opt.value) {
                <button
                  type="button"
                  role="radio"
                  [attr.aria-checked]="processingMode() === opt.value"
                  [attr.data-testid]="opt.testId"
                  (click)="onModeChanged(opt.value)"
                  class="p-3 rounded-[var(--lsm-radius-control)] border text-left transition-colors cursor-pointer"
                  [class]="
                    processingMode() === opt.value
                      ? 'bg-[var(--lsm-surface-subtle)] border-[var(--lsm-primary)] text-[var(--lsm-ink-primary)]'
                      : 'bg-[var(--lsm-surface)] border-[var(--lsm-border-control)] text-[var(--lsm-ink-secondary)] hover:bg-[var(--lsm-surface-subtle)]'
                  "
                >
                  <div class="flex items-center justify-between gap-2">
                    <span class="text-[13px] font-semibold text-[var(--lsm-ink-primary)]">
                      {{ opt.label }}
                    </span>
                    <span class="font-mono-tabular text-[11px] text-[var(--lsm-primary)]">
                      {{ opt.flag }}
                    </span>
                  </div>
                  <p class="m-0 mt-1 text-[11px] leading-snug text-[var(--lsm-ink-secondary)]">
                    {{ opt.hint }}
                  </p>
                </button>
              }
            </div>

            @if (processingMode() === 'hybrid') {
              <div class="flex flex-col gap-1.5 max-w-xs">
                <label
                  for="profile-moe-cache-mib"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Cache MoE na VRAM (--moe-cache-mib, mínimo 256 MiB)
                </label>
                <input
                  id="profile-moe-cache-mib"
                  type="number"
                  min="256"
                  step="256"
                  [ngModel]="moeCacheMib() ?? ''"
                  (ngModelChange)="moeCacheMib.set(asOptionalInt($event)); scheduleRefresh()"
                  data-testid="input-moe-cache-mib"
                  placeholder="4864"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                />
              </div>
            }
          </section>

          <!-- 3. Arquivos -->
          <section
            aria-labelledby="section-arquivos"
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-4"
          >
            <h2
              id="section-arquivos"
              class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]"
            >
              Arquivos
            </h2>

            <!-- Executável global ou por perfil -->
            <div
              class="rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-chip)] p-3 flex flex-col gap-2"
            >
              <div class="flex flex-wrap items-center justify-between gap-2">
                <span class="text-[12px] font-medium text-[var(--lsm-ink-primary)]">
                  Executável (llama-server.exe)
                </span>
                <div class="flex flex-wrap items-center gap-2">
                  @if (!customExecutableOpen()) {
                    <button
                      type="button"
                      (click)="goToSettings()"
                      class="text-[12px] font-medium text-[var(--lsm-primary)] hover:underline cursor-pointer"
                    >
                      Configurar global
                    </button>
                    <button
                      type="button"
                      data-testid="btn-override-executable"
                      (click)="customExecutableOpen.set(true)"
                      class="text-[12px] font-medium text-[var(--lsm-ink-primary)] hover:underline cursor-pointer"
                    >
                      Alterar neste perfil
                    </button>
                  } @else {
                    <button
                      type="button"
                      data-testid="btn-use-global-executable"
                      (click)="resetExecutableToGlobal()"
                      class="text-[12px] font-medium text-[var(--lsm-primary)] hover:underline cursor-pointer"
                    >
                      Usar executável global
                    </button>
                  }
                </div>
              </div>

              @if (!customExecutableOpen()) {
                <div class="font-mono-tabular text-[12px] text-[var(--lsm-ink-secondary)] break-all">
                  Usando global:
                  {{ globalExecutablePath() || 'não configurado (defina em Configurações)' }}
                </div>
              } @else {
                <div class="flex flex-col sm:flex-row gap-2">
                  <label for="profile-executable" class="sr-only">
                    Executável específico do perfil (llama-server.exe)
                  </label>
                  <input
                    id="profile-executable"
                    type="text"
                    [ngModel]="executablePath()"
                    (ngModelChange)="executablePath.set($event); scheduleRefresh()"
                    data-testid="input-executable-path"
                    placeholder="C:\\llama.cpp\\build\\bin\\Release\\llama-server.exe"
                    class="flex-1 min-w-0 min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                  />
                  <lsm-action-button
                    variant="secondary"
                    icon="folder_open"
                    testId="btn-browse-profile-executable"
                    (pressed)="browseExecutable()"
                  >
                    Explorar
                  </lsm-action-button>
                </div>
              }
            </div>

            <!-- Modelo principal -->
            <div class="flex flex-col gap-1.5">
              <label
                for="profile-model-path"
                class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
              >
                Arquivo de modelo (.gguf)
              </label>
              <div class="flex flex-col sm:flex-row gap-2">
                <input
                  id="profile-model-path"
                  type="text"
                  [ngModel]="modelPath()"
                  (ngModelChange)="modelPath.set($event); scheduleRefresh()"
                  data-testid="input-model-path"
                  placeholder="D:\\models\\modelo.gguf"
                  class="flex-1 min-w-0 min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                />
                <lsm-action-button
                  variant="secondary"
                  icon="folder_open"
                  testId="btn-browse-model"
                  (pressed)="browseModel()"
                >
                  Selecionar GGUF
                </lsm-action-button>
              </div>
            </div>

            <!-- Modelo Draft / Decodificação Especulativa (oculto em Embedding) -->
            @if (role() !== 'embedding') {
              <div class="pt-2 border-t border-[var(--lsm-border-subtle)] flex flex-col gap-3">
                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-draft-model"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Modelo draft (.gguf, --model-draft, opcional)
                  </label>
                  <div class="flex flex-col sm:flex-row gap-2">
                    <input
                      id="profile-draft-model"
                      type="text"
                      [ngModel]="draftModelPath()"
                      (ngModelChange)="draftModelPath.set($event); scheduleRefresh()"
                      data-testid="input-draft-model-path"
                      placeholder="D:\\models\\draft.gguf"
                      class="flex-1 min-w-0 min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                    />
                    <lsm-action-button
                      variant="secondary"
                      icon="folder_open"
                      testId="btn-browse-draft-model"
                      (pressed)="browseDraftModel()"
                    >
                      Explorar
                    </lsm-action-button>
                  </div>
                </div>

                <div class="grid grid-cols-1 sm:grid-cols-3 gap-3">
                  <div class="flex flex-col gap-1.5">
                    <label
                      for="profile-draft-ngl"
                      class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                    >
                      Camadas draft (-ngld)
                    </label>
                    <input
                      id="profile-draft-ngl"
                      type="number"
                      min="0"
                      max="999"
                      [ngModel]="draftNgl() ?? ''"
                      (ngModelChange)="draftNgl.set(asOptionalInt($event)); scheduleRefresh()"
                      placeholder="999 (padrão)"
                      class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                    />
                  </div>

                  <div class="flex flex-col gap-1.5">
                    <label
                      for="profile-spec-type"
                      class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                    >
                      Tipo especulativo (--spec-type)
                    </label>
                    <input
                      id="profile-spec-type"
                      type="text"
                      [ngModel]="specType()"
                      (ngModelChange)="specType.set($event); scheduleRefresh()"
                      placeholder="Ex.: draft-mtp"
                      class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                    />
                  </div>

                  <div class="flex flex-col gap-1.5">
                    <label
                      for="profile-spec-draft-n-max"
                      class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                    >
                      Máx. tokens draft (1 a 64)
                    </label>
                    <input
                      id="profile-spec-draft-n-max"
                      type="number"
                      min="1"
                      max="64"
                      [ngModel]="specDraftNMax() ?? ''"
                      (ngModelChange)="specDraftNMax.set(asOptionalInt($event)); scheduleRefresh()"
                      placeholder="Omitir"
                      class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                    />
                  </div>
                </div>
              </div>
            }

            <!-- Projetor multimodal mmproj -->
            <div class="pt-2 border-t border-[var(--lsm-border-subtle)] flex flex-col gap-2.5">
              <div class="flex flex-col gap-1.5">
                <label
                  for="profile-mmproj-path"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Projetor multimodal mmproj (.gguf, --mmproj, opcional)
                </label>
                <div class="flex flex-col sm:flex-row gap-2">
                  <input
                    id="profile-mmproj-path"
                    type="text"
                    [ngModel]="mmprojPath()"
                    (ngModelChange)="mmprojPath.set($event); scheduleRefresh()"
                    data-testid="input-mmproj-path"
                    placeholder="D:\\models\\mmproj.gguf"
                    class="flex-1 min-w-0 min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                  />
                  <lsm-action-button
                    variant="secondary"
                    icon="folder_open"
                    testId="btn-browse-mmproj"
                    (pressed)="browseMmproj()"
                  >
                    Explorar
                  </lsm-action-button>
                </div>
              </div>

              <label
                class="flex items-start gap-3 p-2 rounded-[var(--lsm-radius-control)] hover:bg-[var(--lsm-surface-subtle)] transition-colors cursor-pointer"
              >
                <input
                  type="checkbox"
                  [ngModel]="mmprojCpu()"
                  (ngModelChange)="mmprojCpu.set($event); scheduleRefresh()"
                  data-testid="toggle-mmproj-cpu"
                  class="mt-0.5 w-4 h-4 shrink-0 accent-[var(--lsm-primary)] cursor-pointer"
                />
                <span class="flex flex-col gap-0.5">
                  <span class="text-[13px] font-medium text-[var(--lsm-ink-primary)]">
                    Processar mmproj na CPU (--no-mmproj-offload)
                  </span>
                  <span class="text-[12px] text-[var(--lsm-ink-secondary)]">
                    Mantém o projetor visual na RAM do sistema para economizar VRAM.
                  </span>
                </span>
              </label>
            </div>
          </section>

          <!-- 4. Contexto e memória -->
          <section
            aria-labelledby="section-contexto-memoria"
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-4"
          >
            <h2
              id="section-contexto-memoria"
              class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]"
            >
              Contexto e memória
            </h2>

            <div class="grid grid-cols-1 sm:grid-cols-3 gap-3.5">
              <div class="flex flex-col gap-1.5">
                <label
                  for="profile-context-size"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Contexto (-c, mínimo 128)
                </label>
                <input
                  id="profile-context-size"
                  type="number"
                  min="128"
                  step="512"
                  [ngModel]="contextSize()"
                  (ngModelChange)="onContextSizeChanged($event)"
                  data-testid="input-context-size"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
                />
              </div>

              <div class="flex flex-col gap-1.5">
                <label
                  for="profile-parallel"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Slots paralelos (--parallel)
                </label>
                <input
                  id="profile-parallel"
                  type="number"
                  min="-1"
                  max="64"
                  [ngModel]="parallel() ?? ''"
                  (ngModelChange)="parallel.set(asOptionalInt($event)); scheduleRefresh()"
                  placeholder="Padrão (-1 ou 1..64)"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                />
              </div>

              <div class="flex flex-col gap-1.5">
                <label
                  for="profile-fit"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Ajuste automático (--fit)
                </label>
                <select
                  id="profile-fit"
                  [ngModel]="fit() ?? ''"
                  (ngModelChange)="fit.set($event ? $event : null); scheduleRefresh()"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] text-[13px] text-[var(--lsm-ink-primary)]"
                >
                  <option value="">Padrão (omitir)</option>
                  @for (opt of fitOptions; track opt.value) {
                    <option [value]="opt.value">{{ opt.label }}</option>
                  }
                </select>
              </div>

              <div class="flex flex-col gap-1.5">
                <label
                  for="profile-cache-k"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  KV Cache K (--cache-type-k)
                </label>
                <select
                  id="profile-cache-k"
                  [ngModel]="cacheTypeK() ?? ''"
                  (ngModelChange)="cacheTypeK.set($event ? $event : null); scheduleRefresh()"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
                >
                  <option value="">Padrão (omitir)</option>
                  @for (opt of kvCacheOptions; track opt.value) {
                    <option [value]="opt.value">{{ opt.label }}</option>
                  }
                </select>
              </div>

              <div class="flex flex-col gap-1.5">
                <label
                  for="profile-cache-v"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  KV Cache V (--cache-type-v)
                </label>
                <select
                  id="profile-cache-v"
                  [ngModel]="cacheTypeV() ?? ''"
                  (ngModelChange)="cacheTypeV.set($event ? $event : null); scheduleRefresh()"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
                >
                  <option value="">Padrão (omitir)</option>
                  @for (opt of kvCacheOptions; track opt.value) {
                    <option [value]="opt.value">{{ opt.label }}</option>
                  }
                </select>
              </div>

              @if (role() !== 'embedding') {
                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-batch-size"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Batch (-b)
                  </label>
                  <input
                    id="profile-batch-size"
                    type="number"
                    min="1"
                    max="65536"
                    [ngModel]="batchSize() ?? ''"
                    (ngModelChange)="batchSize.set(asOptionalInt($event)); scheduleRefresh()"
                    placeholder="Padrão (omitir)"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                  />
                </div>

                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-ubatch-size"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Micro-batch (-ub)
                  </label>
                  <input
                    id="profile-ubatch-size"
                    type="number"
                    min="1"
                    max="65536"
                    [ngModel]="ubatchSize() ?? ''"
                    (ngModelChange)="ubatchSize.set(asOptionalInt($event)); scheduleRefresh()"
                    placeholder="Padrão (omitir)"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                  />
                </div>
              }
            </div>

            <div class="flex flex-wrap gap-4 pt-1">
              <label
                class="inline-flex items-center gap-2.5 px-2.5 py-2 rounded-[var(--lsm-radius-control)] hover:bg-[var(--lsm-surface-subtle)] cursor-pointer text-[13px] text-[var(--lsm-ink-primary)]"
              >
                <input
                  type="checkbox"
                  [ngModel]="flashAttention()"
                  (ngModelChange)="flashAttention.set($event); scheduleRefresh()"
                  data-testid="toggle-flash-attention"
                  class="w-4 h-4 accent-[var(--lsm-primary)] cursor-pointer"
                />
                <span>
                  Flash Attention (<span class="font-mono-tabular">-fa on</span>)
                </span>
              </label>

              <label
                class="inline-flex items-center gap-2.5 px-2.5 py-2 rounded-[var(--lsm-radius-control)] hover:bg-[var(--lsm-surface-subtle)] cursor-pointer text-[13px] text-[var(--lsm-ink-primary)]"
              >
                <input
                  type="checkbox"
                  [ngModel]="warmup()"
                  (ngModelChange)="warmup.set($event); scheduleRefresh()"
                  data-testid="toggle-warmup"
                  class="w-4 h-4 accent-[var(--lsm-primary)] cursor-pointer"
                />
                <span>
                  Aquecimento inicial (desmarcar emite <span class="font-mono-tabular">--no-warmup</span>)
                </span>
              </label>
            </div>
          </section>

          <!-- 5. Geração OU Embedding (condicional por função) -->
          @if (role() !== 'embedding') {
            <section
              aria-labelledby="section-geracao"
              class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-4"
            >
              <h2
                id="section-geracao"
                class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]"
              >
                Geração
              </h2>

              <div class="grid grid-cols-1 sm:grid-cols-3 gap-3.5">
                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-reasoning-budget"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Orçamento de raciocínio (--reasoning-budget)
                  </label>
                  <input
                    id="profile-reasoning-budget"
                    type="number"
                    min="-1"
                    [ngModel]="reasoningBudget() ?? ''"
                    (ngModelChange)="reasoningBudget.set(asOptionalInt($event)); scheduleRefresh()"
                    placeholder="-1, 0 ou ≥ 1"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                  />
                </div>

                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-reasoning-preserve"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Preservar raciocínio
                  </label>
                  <select
                    id="profile-reasoning-preserve"
                    [ngModel]="reasoningPreserveSelectValue()"
                    (ngModelChange)="onReasoningPreserveChanged($event)"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] text-[13px] text-[var(--lsm-ink-primary)]"
                  >
                    <option value="">Padrão (omitir)</option>
                    <option value="true">Preservar</option>
                    <option value="false">Não preservar (--no-reasoning-preserve)</option>
                  </select>
                </div>

                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-load-mode"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Modo de carga (--load-mode)
                  </label>
                  <select
                    id="profile-load-mode"
                    [ngModel]="loadMode() ?? ''"
                    (ngModelChange)="loadMode.set($event ? $event : null); scheduleRefresh()"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
                  >
                    <option value="">Padrão (omitir)</option>
                    @for (opt of loadModeOptions; track opt.value) {
                      <option [value]="opt.value">{{ opt.label }}</option>
                    }
                  </select>
                </div>

                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-temp"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Temperatura (--temp, 0.0 a 2.0)
                  </label>
                  <input
                    id="profile-temp"
                    type="number"
                    min="0"
                    max="2"
                    step="0.05"
                    [ngModel]="temp() ?? ''"
                    (ngModelChange)="temp.set(asOptionalFloat($event)); scheduleRefresh()"
                    placeholder="Padrão (omitir)"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                  />
                </div>

                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-top-p"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Top-P (--top-p, 0.0 a 1.0)
                  </label>
                  <input
                    id="profile-top-p"
                    type="number"
                    min="0"
                    max="1"
                    step="0.05"
                    [ngModel]="topP() ?? ''"
                    (ngModelChange)="topP.set(asOptionalFloat($event)); scheduleRefresh()"
                    placeholder="Padrão (omitir)"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                  />
                </div>

                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-top-k"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Top-K (--top-k, 0 a 1000)
                  </label>
                  <input
                    id="profile-top-k"
                    type="number"
                    min="0"
                    max="1000"
                    [ngModel]="topK() ?? ''"
                    (ngModelChange)="topK.set(asOptionalInt($event)); scheduleRefresh()"
                    placeholder="Padrão (omitir)"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                  />
                </div>

                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-threads"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Threads (-t, 1 a 256)
                  </label>
                  <input
                    id="profile-threads"
                    type="number"
                    min="1"
                    max="256"
                    [ngModel]="threads() ?? ''"
                    (ngModelChange)="threads.set(asOptionalInt($event)); scheduleRefresh()"
                    placeholder="Auto"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                  />
                </div>

                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-seed"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Seed (--seed, opcional)
                  </label>
                  <input
                    id="profile-seed"
                    type="number"
                    [ngModel]="seed() ?? ''"
                    (ngModelChange)="seed.set(asOptionalInt($event)); scheduleRefresh()"
                    placeholder="Aleatória"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                  />
                </div>
              </div>

              <label
                class="inline-flex items-center gap-2.5 px-2.5 py-2 rounded-[var(--lsm-radius-control)] hover:bg-[var(--lsm-surface-subtle)] cursor-pointer text-[13px] text-[var(--lsm-ink-primary)] w-fit"
              >
                <input
                  type="checkbox"
                  [ngModel]="jinja()"
                  (ngModelChange)="jinja.set($event); scheduleRefresh()"
                  data-testid="toggle-jinja"
                  class="w-4 h-4 accent-[var(--lsm-primary)] cursor-pointer"
                />
                <span>
                  Habilitar template Jinja (<span class="font-mono-tabular">--jinja</span>)
                </span>
              </label>
            </section>
          } @else {
            <section
              aria-labelledby="section-embedding"
              class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-4"
            >
              <div class="flex flex-wrap items-center justify-between gap-2">
                <h2
                  id="section-embedding"
                  class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]"
                >
                  Embedding
                </h2>
                <lsm-status-pill label="--embedding automático" tone="primary" />
              </div>

              <div
                class="px-3.5 py-2.5 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-status-warn-bg)] border border-[var(--lsm-status-warn-border)] text-[12px] leading-relaxed text-[var(--lsm-status-warn)]"
              >
                <strong>Dica do model card:</strong> não há padrão oculto para
                <code class="font-mono-tabular">--pooling</code>. Consulte o model card do modelo
                (ex.: <code class="font-mono-tabular">mean</code>,
                <code class="font-mono-tabular">cls</code> ou
                <code class="font-mono-tabular">last</code>) antes de definir, pois o pooling
                errado gera vetores ruins sem acusar erro.
              </div>

              <div class="grid grid-cols-1 sm:grid-cols-3 gap-3.5">
                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-pooling"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Pooling (--pooling)
                  </label>
                  <select
                    id="profile-pooling"
                    [ngModel]="pooling() ?? ''"
                    (ngModelChange)="pooling.set($event ? $event : null); scheduleRefresh()"
                    data-testid="select-pooling"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
                  >
                    <option value="">Não especificar (omitir)</option>
                    @for (opt of poolingOptions; track opt.value) {
                      <option [value]="opt.value">{{ opt.label }}</option>
                    }
                  </select>
                </div>

                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-batch-size"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Batch (-b)
                  </label>
                  <input
                    id="profile-batch-size"
                    type="number"
                    min="1"
                    max="65536"
                    [ngModel]="batchSize() ?? ''"
                    (ngModelChange)="batchSize.set(asOptionalInt($event)); scheduleRefresh()"
                    placeholder="1..65536"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                  />
                </div>

                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-ubatch-size"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Micro-batch (-ub)
                  </label>
                  <input
                    id="profile-ubatch-size"
                    type="number"
                    min="1"
                    max="65536"
                    [ngModel]="ubatchSize() ?? ''"
                    (ngModelChange)="ubatchSize.set(asOptionalInt($event)); scheduleRefresh()"
                    placeholder="1..65536"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                  />
                </div>

                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-threads"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Threads (-t, 1 a 256)
                  </label>
                  <input
                    id="profile-threads"
                    type="number"
                    min="1"
                    max="256"
                    [ngModel]="threads() ?? ''"
                    (ngModelChange)="threads.set(asOptionalInt($event)); scheduleRefresh()"
                    placeholder="Auto"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                  />
                </div>

                <div class="flex flex-col gap-1.5">
                  <label
                    for="profile-load-mode"
                    class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                  >
                    Modo de carga (--load-mode)
                  </label>
                  <select
                    id="profile-load-mode"
                    [ngModel]="loadMode() ?? ''"
                    (ngModelChange)="loadMode.set($event ? $event : null); scheduleRefresh()"
                    class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
                  >
                    <option value="">Padrão (omitir)</option>
                    @for (opt of loadModeOptions; track opt.value) {
                      <option [value]="opt.value">{{ opt.label }}</option>
                    }
                  </select>
                </div>
              </div>
            </section>
          }

          <!-- 6. Servidor -->
          <section
            aria-labelledby="section-servidor"
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-3.5"
          >
            <h2
              id="section-servidor"
              class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]"
            >
              Servidor
            </h2>

            <div class="flex flex-col gap-1.5 max-w-sm">
              <label
                for="profile-host"
                class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
              >
                Endereço de host (--host)
              </label>
              <input
                id="profile-host"
                type="text"
                [ngModel]="host()"
                (ngModelChange)="onHostChanged($event)"
                data-testid="input-host"
                class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
              />
              <span class="text-[11px] text-[var(--lsm-ink-secondary)]">
                Recomendado: <code class="font-mono-tabular">127.0.0.1</code> (somente local).
              </span>
            </div>

            @if (isExternalHost()) {
              <label
                class="flex items-start gap-3 p-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-status-error-bg)] border border-[var(--lsm-status-error-border)] cursor-pointer"
              >
                <input
                  type="checkbox"
                  [ngModel]="allowNetworkExposure()"
                  (ngModelChange)="allowNetworkExposure.set($event)"
                  data-testid="toggle-network-exposure"
                  class="mt-0.5 w-4 h-4 shrink-0 accent-[var(--lsm-status-error)] cursor-pointer"
                />
                <span class="text-[12px] font-medium text-[var(--lsm-status-error)] leading-snug">
                  Confirmo expor este servidor na rede fora de 127.0.0.1 (risco de acesso externo).
                </span>
              </label>
            }
          </section>

          <!-- 7. Avançado (recolhido por padrão) -->
          <section
            aria-labelledby="section-avancado"
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] overflow-hidden"
          >
            <button
              type="button"
              id="section-avancado"
              data-testid="btn-toggle-advanced"
              [attr.aria-expanded]="advancedOpen()"
              aria-controls="profile-advanced-panel"
              (click)="advancedOpen.set(!advancedOpen())"
              class="w-full px-5 py-4 flex items-center justify-between gap-3 text-left hover:bg-[var(--lsm-surface-subtle)] transition-colors cursor-pointer"
            >
              <span class="flex items-center gap-2.5">
                <span class="text-[15px] font-semibold text-[var(--lsm-ink-primary)]">
                  Avançado
                </span>
                <span
                  class="px-2 py-0.5 rounded-[var(--lsm-radius-chip)] bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-chip)] text-[11px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  {{
                    parsedExtraArgs().length > 0
                      ? parsedExtraArgs().length + ' argumento(s)'
                      : 'Argumentos livres'
                  }}
                </span>
              </span>
              <lsm-icon
                [name]="advancedOpen() ? 'expand_less' : 'expand_more'"
                [size]="20"
                class="text-[var(--lsm-ink-secondary)]"
              />
            </button>

            @if (advancedOpen()) {
              <div
                id="profile-advanced-panel"
                class="px-5 pb-5 pt-2 border-t border-[var(--lsm-border-subtle)] flex flex-col gap-2"
              >
                <label
                  for="profile-extra-args"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Argumentos adicionais (separados por espaço)
                </label>
                <input
                  id="profile-extra-args"
                  type="text"
                  [ngModel]="extraArgsText()"
                  (ngModelChange)="extraArgsText.set($event); scheduleRefresh()"
                  data-testid="input-extra-args"
                  placeholder="Ex.: --mlock --no-mmap"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                />
                <p class="m-0 text-[11px] leading-relaxed text-[var(--lsm-ink-secondary)]">
                  Flags controladas pelos campos dedicados (<code class="font-mono-tabular">-m</code>,
                  <code class="font-mono-tabular">-c</code>,
                  <code class="font-mono-tabular">-ngl</code>,
                  <code class="font-mono-tabular">--host</code>,
                  <code class="font-mono-tabular">--port</code>,
                  <code class="font-mono-tabular">--embedding</code>,
                  <code class="font-mono-tabular">--pooling</code>,
                  <code class="font-mono-tabular">--cache-type-k</code> etc.) são recusadas aqui.
                </p>
              </div>
            }
          </section>
        </div>

        <!-- Coluna Direita Sticky: Estimativa de Memória + Linha de Comando -->
        <aside class="lg:sticky lg:top-5 flex flex-col gap-4 min-w-0">
          <!-- Estimativa de Memória -->
          <section
            data-testid="memory-estimate-card"
            aria-labelledby="section-memory-estimate"
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-3.5"
          >
            <div class="flex flex-wrap items-center justify-between gap-2">
              <h2
                id="section-memory-estimate"
                class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]"
              >
                Estimativa de memória
              </h2>
              @if (store.estimatingMemory()) {
                <span class="font-mono-tabular text-[11px] text-[var(--lsm-ink-secondary)]">
                  Calculando...
                </span>
              } @else if (estimateStatusPill(); as pill) {
                <lsm-status-pill [label]="pill.label" [tone]="pill.tone" />
              }
            </div>

            @if (estimate(); as est) {
              @if (processingMode() !== 'cpu_only' || est.vram_total_bytes > 0) {
                <div
                  class="p-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-bg)] border border-[var(--lsm-border-subtle)]"
                >
                  <lsm-metric-bar
                    label="VRAM estimada"
                    [totalLabel]="vramTotalLabel(est)"
                    [segments]="vramSegments(est)"
                  />
                </div>
              }

              @if (processingMode() !== 'gpu' || est.ram_total_bytes > 0) {
                <div
                  class="p-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-bg)] border border-[var(--lsm-border-subtle)]"
                >
                  <lsm-metric-bar
                    label="RAM estimada"
                    [totalLabel]="ramTotalLabel(est)"
                    [segments]="ramSegments(est)"
                  />
                </div>
              }

              <dl class="m-0 grid grid-cols-2 gap-x-3 gap-y-1.5 text-[12px]">
                <dt class="text-[var(--lsm-ink-secondary)]">Pesos / MoE / Draft</dt>
                <dd class="m-0 text-right font-mono-tabular text-[var(--lsm-ink-primary)]">
                  {{ formatMemory(est.vram_layers_bytes) }}
                </dd>

                <dt class="text-[var(--lsm-ink-secondary)]">KV Cache estimado</dt>
                <dd class="m-0 text-right font-mono-tabular text-[var(--lsm-ink-primary)]">
                  {{ formatMemory(est.vram_kv_cache_bytes) }}
                </dd>

                <dt class="text-[var(--lsm-ink-secondary)]">Margem runtime</dt>
                <dd class="m-0 text-right font-mono-tabular text-[var(--lsm-ink-primary)]">
                  {{ formatMemory(est.vram_overhead_bytes) }}
                </dd>

                <dt class="text-[var(--lsm-ink-secondary)]">Pesos na RAM</dt>
                <dd class="m-0 text-right font-mono-tabular text-[var(--lsm-ink-primary)]">
                  {{ formatMemory(est.ram_weights_bytes) }}
                </dd>

                @if (est.vram_free_bytes !== null) {
                  <dt class="text-[var(--lsm-ink-secondary)]">VRAM livre / reserva</dt>
                  <dd class="m-0 text-right font-mono-tabular text-[var(--lsm-ink-tertiary)]">
                    {{ formatMemory(est.vram_free_bytes) }} /
                    {{ formatMemory(est.effective_vram_reserve_bytes) }}
                  </dd>
                }
              </dl>

              @if (est.message; as msg) {
                <div
                  [attr.role]="est.status === 'ram_insufficient' ? 'alert' : 'status'"
                  class="px-3 py-2.5 rounded-[var(--lsm-radius-control)] border text-[12px] leading-snug flex items-start gap-2"
                  [class]="
                    est.status === 'ram_insufficient'
                      ? 'bg-[var(--lsm-status-error-bg)] border-[var(--lsm-status-error-border)] text-[var(--lsm-status-error)]'
                      : 'bg-[var(--lsm-status-warn-bg)] border-[var(--lsm-status-warn-border)] text-[var(--lsm-status-warn)]'
                  "
                >
                  <lsm-icon
                    [name]="est.status === 'ram_insufficient' ? 'error' : 'warning'"
                    [size]="16"
                    class="mt-0.5 shrink-0"
                  />
                  <span>{{ msg }}</span>
                </div>
              }
            } @else {
              <p class="m-0 text-[12px] leading-relaxed text-[var(--lsm-ink-secondary)]">
                Selecione um arquivo <code class="font-mono-tabular">.gguf</code> válido para calcular a estimativa de VRAM e RAM antes de salvar.
              </p>
            }
          </section>

          <!-- Linha de comando -->
          <section
            data-testid="command-preview"
            aria-labelledby="section-command-preview"
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-3"
          >
            <div class="flex items-center justify-between gap-2">
              <h2
                id="section-command-preview"
                class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]"
              >
                Linha de comando
              </h2>
              <lsm-action-button
                variant="ghost"
                icon="content_copy"
                testId="btn-copy-command"
                [disabled]="!preview()?.display_line"
                (pressed)="copyCommandPreview()"
              >
                Copiar
              </lsm-action-button>
            </div>

            <p class="m-0 text-[11px] text-[var(--lsm-ink-secondary)]">
              Executado diretamente como vetor de argumentos (sem shell nem scripts externos).
            </p>

            <div
              class="rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-chip)] p-3 max-h-56 overflow-y-auto"
            >
              <code
                data-testid="command-preview-text"
                class="font-mono-tabular text-[12px] leading-relaxed text-[var(--lsm-ink-primary)] break-all select-all"
              >
                {{ preview()?.display_line || 'Preencha os campos para visualizar o comando.' }}
              </code>
            </div>
          </section>
        </aside>
      </div>

      <!-- Rodapé de Ações -->
      <footer
        class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] px-5 py-3.5 flex flex-wrap items-center justify-between gap-3"
      >
        <lsm-action-button
          variant="danger"
          icon="delete"
          testId="btn-delete-profile"
          [disabled]="isDefaultProfile() || creatingNew() || isSelectedInstanceBusy() || saving()"
          (pressed)="deleteCurrent()"
        >
          Excluir perfil
        </lsm-action-button>

        <div class="flex flex-wrap items-center gap-2.5">
          <lsm-action-button
            variant="secondary"
            icon="play_arrow"
            testId="btn-save-activate"
            [disabled]="saving() || isSelectedInstanceBusy()"
            (pressed)="saveAndActivate()"
          >
            Salvar e ativar
          </lsm-action-button>

          <lsm-action-button
            variant="primary"
            icon="save"
            testId="btn-save-profile"
            [disabled]="saving() || isSelectedInstanceBusy()"
            (pressed)="saveOnly()"
          >
            {{ saving() ? 'Salvando...' : 'Salvar' }}
          </lsm-action-button>
        </div>
      </footer>
    </div>
  `,
})
export class ProfilesViewComponent {
  readonly store = inject(InstancesStore);
  private readonly api = inject(TauriClientService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly menuWrapperRef = viewChild<ElementRef<HTMLElement>>('menuWrapper');

  readonly roleOptions = ROLE_OPTIONS;
  readonly modeOptions = MODE_OPTIONS;
  readonly kvCacheOptions = KV_CACHE_OPTIONS;
  readonly fitOptions = FIT_OPTIONS;
  readonly loadModeOptions = LOAD_MODE_OPTIONS;
  readonly poolingOptions = POOLING_OPTIONS;

  readonly creatingNew = signal<boolean>(false);
  readonly menuOpen = signal<boolean>(false);
  readonly advancedOpen = signal<boolean>(false);
  readonly customExecutableOpen = signal<boolean>(false);
  readonly saving = signal<boolean>(false);

  // Form signals (ProfileInput)
  readonly slug = signal<string>('');
  readonly name = signal<string>('');
  readonly role = signal<ProfileRole>('principal');
  readonly startWithApp = signal<boolean>(false);
  readonly processingMode = signal<ProcessingMode>('gpu');
  readonly executablePath = signal<string>('');
  readonly modelPath = signal<string>('');
  readonly alias = signal<string>('');
  readonly moeCacheMib = signal<number | null>(null);
  readonly draftModelPath = signal<string>('');
  readonly draftNgl = signal<number | null>(null);
  readonly specType = signal<string>('');
  readonly specDraftNMax = signal<number | null>(null);
  readonly mmprojPath = signal<string>('');
  readonly mmprojCpu = signal<boolean>(false);
  readonly contextSize = signal<number>(4096);
  readonly parallel = signal<number | null>(null);
  readonly fit = signal<FitMode | null>(null);
  readonly flashAttention = signal<boolean>(false);
  readonly warmup = signal<boolean>(true);
  readonly batchSize = signal<number | null>(null);
  readonly ubatchSize = signal<number | null>(null);
  readonly cacheTypeK = signal<KvCacheType | null>(null);
  readonly cacheTypeV = signal<KvCacheType | null>(null);
  readonly reasoningBudget = signal<number | null>(null);
  readonly reasoningPreserve = signal<boolean | null>(null);
  readonly temp = signal<number | null>(null);
  readonly topP = signal<number | null>(null);
  readonly topK = signal<number | null>(null);
  readonly threads = signal<number | null>(null);
  readonly seed = signal<number | null>(null);
  readonly jinja = signal<boolean>(false);
  readonly loadMode = signal<LoadMode | null>(null);
  readonly pooling = signal<PoolingType | null>(null);
  readonly host = signal<string>('127.0.0.1');
  readonly allowNetworkExposure = signal<boolean>(false);
  readonly port = signal<number>(11435);
  readonly extraArgsText = signal<string>('');

  readonly preview = signal<CommandPreview | null>(null);
  protected readonly estimate = computed(() => this.store.memoryEstimate());

  private portManuallyEdited = false;
  private startWithAppManuallyEdited = false;
  private lastLoadedKey: string | null = null;
  private lastSelectedStoreId: string | null = null;
  private refreshTimer: ReturnType<typeof setTimeout> | null = null;

  readonly selectedProfile = computed<Profile | null>(() => {
    const id = this.store.selectedProfileId();
    return this.store.profiles().find((p) => p.id === id) ?? this.store.profiles()[0] ?? null;
  });

  protected readonly selectorValue = computed(() =>
    this.creatingNew() ? '__new__' : (this.selectedProfile()?.id ?? ''),
  );

  protected readonly globalExecutablePath = computed(
    () => this.store.settings()?.global_executable_path?.trim() ?? '',
  );

  protected readonly parsedExtraArgs = computed(() =>
    this.extraArgsText()
      .split(/\s+/)
      .map((item) => item.trim())
      .filter((item) => item.length > 0),
  );

  protected readonly isDefaultProfile = computed(
    () => !this.creatingNew() && Boolean(this.selectedProfile()?.is_default),
  );

  protected readonly isSelectedInstanceBusy = computed(() => {
    if (this.creatingNew()) return false;
    const id = this.selectedProfile()?.id;
    if (!id) return false;
    const inst = this.store.instances().find((item) => item.profile_id === id);
    return Boolean(inst && inst.status !== 'stopped' && inst.status !== 'error');
  });

  protected readonly isDefaultInstanceBusy = computed(() => {
    const inst = this.store.instances().find((item) => item.profile_id === 'default');
    return Boolean(inst && inst.status !== 'stopped' && inst.status !== 'error');
  });

  protected readonly isExternalHost = computed(() => {
    const h = this.host().trim().toLowerCase();
    return h !== '' && h !== '127.0.0.1' && h !== 'localhost' && h !== '::1';
  });

  protected readonly reasoningPreserveSelectValue = computed(() => {
    const val = this.reasoningPreserve();
    if (val === true) return 'true';
    if (val === false) return 'false';
    return '';
  });

  protected readonly estimateStatusPill = computed<{
    label: string;
    tone: StatusPillTone;
  } | null>(() => {
    const est = this.estimate();
    if (!est) return null;
    switch (est.status as MemoryEstimateStatus) {
      case 'ok':
        return { label: 'Cabe na memória', tone: 'active' };
      case 'vram_low_warning':
        return { label: 'Pouca VRAM (aviso)', tone: 'warn' };
      case 'vram_unavailable_warning':
        return { label: 'VRAM indisponível', tone: 'warn' };
      case 'ram_insufficient':
        return { label: 'RAM insuficiente', tone: 'error' };
    }
  });

  constructor() {
    this.destroyRef.onDestroy(() => {
      if (this.refreshTimer !== null) {
        clearTimeout(this.refreshTimer);
        this.refreshTimer = null;
      }
    });

    effect(() => {
      const storeSelectedId = this.store.selectedProfileId();
      if (
        this.lastSelectedStoreId !== null &&
        storeSelectedId !== this.lastSelectedStoreId &&
        this.creatingNew()
      ) {
        untracked(() => this.creatingNew.set(false));
      }
      this.lastSelectedStoreId = storeSelectedId;

      const creating = this.creatingNew();
      const profile = this.selectedProfile();
      const key = creating
        ? '__creating__'
        : `${profile?.id ?? 'none'}:${profile?.updated_at_utc ?? ''}`;

      if (key === this.lastLoadedKey) {
        return;
      }
      this.lastLoadedKey = key;

      untracked(() => {
        if (creating || !profile) {
          this.loadNewProfileDefaults();
        } else {
          this.loadProfile(profile);
        }
        void this.refreshOutputsNow();
      });
    });
  }

  roleLabel(role: ProfileRole): string {
    return roleDisplayLabel(role);
  }

  formatMemory(bytes: number): string {
    return formatBytes(bytes);
  }

  asOptionalInt(raw: string | number): number | null {
    return parseOptionalInt(String(raw ?? ''));
  }

  asOptionalFloat(raw: string | number): number | null {
    return parseOptionalFloat(String(raw ?? ''));
  }

  onSelectorChanged(value: string): void {
    if (value === '__new__') {
      return;
    }
    this.selectProfile(value);
  }

  selectProfile(id: string): void {
    this.creatingNew.set(false);
    this.menuOpen.set(false);
    this.store.actionError.set(null);
    this.store.selectedProfileId.set(id);
  }

  startCreate(): void {
    this.menuOpen.set(false);
    this.store.actionError.set(null);
    this.lastLoadedKey = null;
    this.creatingNew.set(true);
  }

  toggleMenu(): void {
    this.menuOpen.update((open) => !open);
  }

  protected onDocumentEscape(): void {
    if (this.menuOpen()) {
      this.menuOpen.set(false);
    }
  }

  protected onDocumentClick(event: MouseEvent): void {
    if (!this.menuOpen()) return;
    const wrapper = this.menuWrapperRef()?.nativeElement;
    if (wrapper && event.target instanceof Node && !wrapper.contains(event.target)) {
      this.menuOpen.set(false);
    }
  }

  goToSettings(): void {
    this.store.activeTab.set('settings');
  }

  resetExecutableToGlobal(): void {
    this.executablePath.set('');
    this.customExecutableOpen.set(false);
    this.scheduleRefresh();
  }

  onRoleChanged(nextRole: ProfileRole): void {
    this.role.set(nextRole);
    if (this.creatingNew() && !this.startWithAppManuallyEdited) {
      this.startWithApp.set(nextRole === 'auxiliary');
    }
    if (!this.portManuallyEdited || this.creatingNew()) {
      void this.suggestPortForCurrentRole();
    }
    this.scheduleRefresh();
  }

  onStartWithAppToggle(checked: boolean): void {
    this.startWithAppManuallyEdited = true;
    this.startWithApp.set(checked);
  }

  onPortInput(raw: string | number): void {
    this.portManuallyEdited = true;
    const parsed = parseOptionalInt(String(raw ?? ''));
    this.port.set(parsed ?? 11435);
    this.scheduleRefresh();
  }

  async suggestPortForCurrentRole(): Promise<void> {
    const suggested = await this.store.suggestNextPort(this.role());
    this.port.set(suggested);
    this.scheduleRefresh();
  }

  onModeChanged(nextMode: ProcessingMode): void {
    this.processingMode.set(nextMode);
    if (nextMode === 'hybrid' && (this.moeCacheMib() === null || this.moeCacheMib()! < 256)) {
      this.moeCacheMib.set(DEFAULT_MOE_CACHE_MIB);
    }
    this.scheduleRefresh();
  }

  onContextSizeChanged(raw: string | number): void {
    const parsed = parseOptionalInt(String(raw ?? ''));
    this.contextSize.set(parsed ?? 4096);
    this.scheduleRefresh();
  }

  onReasoningPreserveChanged(value: string): void {
    if (value === 'true') {
      this.reasoningPreserve.set(true);
    } else if (value === 'false') {
      this.reasoningPreserve.set(false);
    } else {
      this.reasoningPreserve.set(null);
    }
    this.scheduleRefresh();
  }

  onHostChanged(value: string): void {
    this.host.set(value);
    if (!this.isExternalHost()) {
      this.allowNetworkExposure.set(false);
    }
    this.scheduleRefresh();
  }

  async browseExecutable(): Promise<void> {
    const picked = await this.api.pickFile(
      'Selecionar llama-server.exe',
      ['exe'],
      'Executável Windows',
    );
    if (picked) {
      this.executablePath.set(picked);
      this.customExecutableOpen.set(true);
      this.scheduleRefresh();
    }
  }

  async browseModel(): Promise<void> {
    const picked = await this.api.pickFile('Selecionar Modelo GGUF', ['gguf'], 'Modelos GGUF');
    if (picked) {
      this.modelPath.set(picked);
      this.scheduleRefresh();
    }
  }

  async browseDraftModel(): Promise<void> {
    const picked = await this.api.pickFile('Selecionar Modelo Draft GGUF', ['gguf'], 'Modelos GGUF');
    if (picked) {
      this.draftModelPath.set(picked);
      this.scheduleRefresh();
    }
  }

  async browseMmproj(): Promise<void> {
    const picked = await this.api.pickFile(
      'Selecionar Projetor mmproj GGUF',
      ['gguf'],
      'Modelos GGUF',
    );
    if (picked) {
      this.mmprojPath.set(picked);
      this.scheduleRefresh();
    }
  }

  async copyCommandPreview(): Promise<void> {
    const line = this.preview()?.display_line;
    if (!line) return;
    try {
      await navigator.clipboard.writeText(line);
      this.store.showToast('Linha de comando copiada.');
    } catch {
      this.store.showToast('Não foi possível copiar a linha de comando.');
    }
  }

  async duplicateCurrent(): Promise<void> {
    const p = this.selectedProfile();
    if (!p || this.creatingNew()) return;
    this.menuOpen.set(false);
    const nextPort = await this.store.suggestNextPort(p.role);
    const copyName = this.buildUniqueCopyName(p.name);
    const copy = await this.store.duplicateProfile(p.id, copyName, nextPort);
    if (copy) {
      this.creatingNew.set(false);
    }
  }

  async restoreDefault(): Promise<void> {
    this.menuOpen.set(false);
    await this.store.restoreDefaultProfile();
    this.creatingNew.set(false);
    this.store.selectedProfileId.set('default');
  }

  async deleteCurrent(): Promise<void> {
    const p = this.selectedProfile();
    if (!p || p.is_default || this.creatingNew()) return;
    await this.store.deleteProfile(p.id);
  }

  async saveOnly(): Promise<Profile | null> {
    this.saving.set(true);
    try {
      const id = this.creatingNew() ? null : (this.selectedProfile()?.id ?? null);
      const saved = await this.store.saveProfile(id, this.buildInput());
      if (saved) {
        this.creatingNew.set(false);
        this.lastLoadedKey = null;
        this.store.selectedProfileId.set(saved.id);
      }
      return saved;
    } finally {
      this.saving.set(false);
    }
  }

  async saveAndActivate(): Promise<void> {
    const saved = await this.saveOnly();
    if (!saved) return;
    await this.store.startInstance(saved.id);
    if (!this.store.actionError()) {
      this.store.activeTab.set('instances');
    }
  }

  vramTotalLabel(est: MemoryEstimate): string {
    if (est.vram_free_bytes !== null) {
      return `${formatBytes(est.vram_total_bytes)} / ${formatBytes(est.vram_free_bytes)} livres`;
    }
    return formatBytes(est.vram_total_bytes);
  }

  ramTotalLabel(est: MemoryEstimate): string {
    return `${formatBytes(est.ram_total_bytes)} / ${formatBytes(est.ram_free_bytes)} livres`;
  }

  vramSegments(est: MemoryEstimate): MetricBarSegment[] {
    const denominator = Math.max(
      est.vram_free_bytes ?? 0,
      est.vram_total_bytes,
      1,
    );
    return [
      {
        label: 'Pesos',
        ratio: est.vram_layers_bytes / denominator,
        colorToken: '--lsm-primary',
      },
      {
        label: 'KV Cache',
        ratio: est.vram_kv_cache_bytes / denominator,
        colorToken: '--lsm-status-active',
      },
      {
        label: 'Margem',
        ratio: est.vram_overhead_bytes / denominator,
        colorToken: '--lsm-status-warn',
      },
    ];
  }

  ramSegments(est: MemoryEstimate): MetricBarSegment[] {
    const denominator = Math.max(est.ram_free_bytes, est.ram_total_bytes, 1);
    return [
      {
        label: 'Pesos na RAM',
        ratio: est.ram_weights_bytes / denominator,
        colorToken: '--lsm-accent-ram',
      },
    ];
  }

  scheduleRefresh(): void {
    if (this.refreshTimer !== null) {
      clearTimeout(this.refreshTimer);
    }
    this.refreshTimer = setTimeout(() => {
      this.refreshTimer = null;
      void this.refreshOutputsNow();
    }, ESTIMATE_DEBOUNCE_MS);
  }

  private async refreshOutputsNow(): Promise<void> {
    const input = this.buildInput();
    try {
      const [preview] = await Promise.all([
        this.api.previewProfileCommand(input),
        this.store.estimateProfileMemory(input),
      ]);
      this.preview.set(preview);
    } catch {
      // Ignore transient preview errors while editing
    }
  }

  private loadNewProfileDefaults(): void {
    this.portManuallyEdited = false;
    this.startWithAppManuallyEdited = false;
    this.advancedOpen.set(false);
    this.customExecutableOpen.set(false);

    this.slug.set('');
    this.name.set('Novo Perfil');
    this.role.set('principal');
    this.startWithApp.set(false);
    this.processingMode.set('gpu');
    this.executablePath.set('');
    this.modelPath.set('');
    this.alias.set('');
    this.moeCacheMib.set(null);
    this.draftModelPath.set('');
    this.draftNgl.set(null);
    this.specType.set('');
    this.specDraftNMax.set(null);
    this.mmprojPath.set('');
    this.mmprojCpu.set(false);
    this.contextSize.set(4096);
    this.parallel.set(null);
    this.fit.set(null);
    this.flashAttention.set(false);
    this.warmup.set(true);
    this.batchSize.set(null);
    this.ubatchSize.set(null);
    this.cacheTypeK.set(null);
    this.cacheTypeV.set(null);
    this.reasoningBudget.set(null);
    this.reasoningPreserve.set(null);
    this.temp.set(null);
    this.topP.set(null);
    this.topK.set(null);
    this.threads.set(null);
    this.seed.set(null);
    this.jinja.set(false);
    this.loadMode.set(null);
    this.pooling.set(null);
    this.host.set('127.0.0.1');
    this.allowNetworkExposure.set(false);
    this.port.set(11435);
    this.extraArgsText.set('');

    void this.suggestPortForCurrentRole();
  }

  private loadProfile(p: Profile): void {
    this.portManuallyEdited = true;
    this.startWithAppManuallyEdited = true;
    this.advancedOpen.set(false);
    this.customExecutableOpen.set(Boolean(p.executable_path?.trim()));

    this.slug.set(p.slug);
    this.name.set(p.name);
    this.role.set(p.role);
    this.startWithApp.set(p.start_with_app);
    this.processingMode.set(p.processing_mode);
    this.executablePath.set(p.executable_path ?? '');
    this.modelPath.set(p.model_path);
    this.alias.set(p.alias ?? '');
    this.moeCacheMib.set(p.moe_cache_mib);
    this.draftModelPath.set(p.draft_model_path ?? '');
    this.draftNgl.set(p.draft_ngl);
    this.specType.set(p.spec_type ?? '');
    this.specDraftNMax.set(p.spec_draft_n_max);
    this.mmprojPath.set(p.mmproj_path ?? '');
    this.mmprojCpu.set(p.mmproj_cpu);
    this.contextSize.set(p.context_size);
    this.parallel.set(p.parallel);
    this.fit.set(p.fit);
    this.flashAttention.set(p.flash_attention);
    this.warmup.set(p.warmup);
    this.batchSize.set(p.batch_size);
    this.ubatchSize.set(p.ubatch_size);
    this.cacheTypeK.set(p.cache_type_k);
    this.cacheTypeV.set(p.cache_type_v);
    this.reasoningBudget.set(p.reasoning_budget);
    this.reasoningPreserve.set(p.reasoning_preserve);
    this.temp.set(p.temp);
    this.topP.set(p.top_p);
    this.topK.set(p.top_k);
    this.threads.set(p.threads);
    this.seed.set(p.seed);
    this.jinja.set(p.jinja);
    this.loadMode.set(p.load_mode);
    this.pooling.set(p.pooling);
    this.host.set(p.host);
    this.allowNetworkExposure.set(p.allow_network_exposure);
    this.port.set(p.port);
    this.extraArgsText.set(p.extra_args.join(' '));
  }

  private buildUniqueCopyName(baseName: string): string {
    const existing = new Set(this.store.profiles().map((item) => item.name.trim().toLowerCase()));
    const first = `${baseName} (Cópia)`;
    if (!existing.has(first.toLowerCase())) {
      return first;
    }
    let idx = 2;
    while (idx < 100) {
      const candidate = `${baseName} (Cópia ${idx})`;
      if (!existing.has(candidate.toLowerCase())) {
        return candidate;
      }
      idx += 1;
    }
    return `${baseName} (${Date.now()})`;
  }

  private buildInput(): ProfileInput {
    const isEmbedding = this.role() === 'embedding';
    const isHybrid = this.processingMode() === 'hybrid';
    const draftPath = isEmbedding ? null : trimToNull(this.draftModelPath());

    return {
      slug: trimToNull(this.slug()),
      name: this.name(),
      role: this.role(),
      start_with_app: this.startWithApp(),
      processing_mode: this.processingMode(),
      executable_path: trimToNull(this.executablePath()),
      model_path: this.modelPath(),
      alias: trimToNull(this.alias()),
      moe_cache_mib: isHybrid ? this.moeCacheMib() : null,
      draft_model_path: draftPath,
      draft_ngl: draftPath ? this.draftNgl() : null,
      spec_type: isEmbedding ? null : trimToNull(this.specType()),
      spec_draft_n_max: isEmbedding ? null : this.specDraftNMax(),
      mmproj_path: trimToNull(this.mmprojPath()),
      mmproj_cpu: this.mmprojCpu(),
      context_size: this.contextSize(),
      parallel: this.parallel(),
      fit: this.fit(),
      flash_attention: this.flashAttention(),
      warmup: this.warmup(),
      batch_size: this.batchSize(),
      ubatch_size: this.ubatchSize(),
      cache_type_k: this.cacheTypeK(),
      cache_type_v: this.cacheTypeV(),
      reasoning_budget: isEmbedding ? null : this.reasoningBudget(),
      reasoning_preserve: isEmbedding ? null : this.reasoningPreserve(),
      temp: isEmbedding ? null : this.temp(),
      top_p: isEmbedding ? null : this.topP(),
      top_k: isEmbedding ? null : this.topK(),
      threads: this.threads(),
      seed: isEmbedding ? null : this.seed(),
      jinja: isEmbedding ? false : this.jinja(),
      load_mode: this.loadMode(),
      pooling: isEmbedding ? this.pooling() : null,
      host: this.host(),
      allow_network_exposure: this.allowNetworkExposure(),
      port: this.port(),
      extra_args: this.parsedExtraArgs(),
    };
  }
}
