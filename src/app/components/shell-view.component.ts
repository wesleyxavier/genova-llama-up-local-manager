import {
  CdkFixedSizeVirtualScroll,
  CdkVirtualForOf,
  CdkVirtualScrollViewport,
} from '@angular/cdk/scrolling';
import {
  ChangeDetectionStrategy,
  Component,
  computed,
  DestroyRef,
  effect,
  ElementRef,
  inject,
  input,
  linkedSignal,
  OnInit,
  signal,
  viewChild,
  viewChildren,
} from '@angular/core';
import { FormsModule } from '@angular/forms';
import { InstancesStore } from '../services/instances.store';
import { parseShellLog } from '../services/shell-log-parser';
import { TauriClientService } from '../services/tauri-client.service';
import { InstanceStatus, LogLevel, ShellLine } from '../types/ipc';
import { ActionButtonComponent } from '../ui/action-button.component';
import { EmptyStateComponent } from '../ui/empty-state.component';
import { IconComponent } from '../ui/icon.component';
import { StatusPillComponent } from '../ui/status-pill.component';
import { AlertBannerComponent } from './alert-banner.component';

export type ShellViewMode = 'single' | 'split' | 'unified';
export type LevelFilter = 'all' | LogLevel;

const VIEWPORT_ITEM_SIZE_PX = 28;
const SCROLL_PAUSE_THRESHOLD_PX = 24;
const SCROLL_RESUME_THRESHOLD_PX = 8;

const STATUS_LABELS: Record<InstanceStatus, string> = {
  active: 'Ativa',
  starting: 'Iniciando',
  restarting: 'Reiniciando',
  stopping: 'Encerrando',
  error: 'Erro',
  stopped: 'Parada',
};

const LEVEL_LABELS: Record<LogLevel, string> = {
  info: 'INFO',
  warn: 'AVISO',
  error: 'ERRO',
  debug: 'DEBUG',
};

/**
 * Filtra linhas de log por consulta textual, nível semântico e origem (stdout/stderr).
 */
export function filterShellLines(
  lines: ShellLine[],
  search: string,
  level: LevelFilter,
  showStdout: boolean,
  showStderr: boolean,
): ShellLine[] {
  const q = search.trim().toLowerCase();
  return lines.filter((l) => {
    if (l.stream === 'stdout' && !showStdout) return false;
    if (l.stream === 'stderr' && !showStderr) return false;
    if (level !== 'all' && l.level !== level) return false;
    if (q && !l.text.toLowerCase().includes(q)) return false;
    return true;
  });
}

/**
 * Tela de Logs em tempo real em tema claro com modos Individual/Split/Unificada,
 * filtros em linha única e lista virtualizada com pausa automática ao rolar.
 */
@Component({
  selector: 'app-shell-view',
  standalone: true,
  imports: [
    FormsModule,
    CdkVirtualScrollViewport,
    CdkFixedSizeVirtualScroll,
    CdkVirtualForOf,
    ActionButtonComponent,
    EmptyStateComponent,
    IconComponent,
    StatusPillComponent,
    AlertBannerComponent,
  ],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    class: 'block h-full min-h-0',
  },
  template: `
    <div
      class="flex flex-col gap-3.5 h-full min-h-0 max-w-[1360px] w-full mx-auto"
      data-testid="shell-view"
    >
      <!-- Cabeçalho e Modos + Ações -->
      <header class="flex flex-wrap items-center justify-between gap-3 shrink-0">
        <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1 min-w-0">
          <h1 class="m-0 text-[22px] font-semibold tracking-tight text-[var(--lsm-ink-primary)]">
            Logs
          </h1>
          <p class="m-0 text-[13px] text-[var(--lsm-ink-secondary)]">
            Saída stdout/stderr ao vivo em buffer virtualizado.
          </p>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <!-- Modos de visualização -->
          <div
            role="group"
            aria-label="Modo de visualização dos logs"
            class="inline-flex items-center p-0.5 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-subtle)]"
          >
            @for (mode of viewModeOptions; track mode.id) {
              <button
                type="button"
                [attr.data-testid]="mode.testId"
                [attr.aria-pressed]="viewMode() === mode.id"
                (click)="selectViewMode(mode.id)"
                class="min-h-[36px] px-3 rounded-[var(--lsm-radius-chip)] text-[13px] inline-flex items-center gap-1.5 transition-colors cursor-pointer whitespace-nowrap focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--lsm-primary)]"
                [class]="
                  viewMode() === mode.id
                    ? 'bg-[var(--lsm-surface)] text-[var(--lsm-primary)] font-semibold shadow-xs border border-[var(--lsm-border-control)]'
                    : 'bg-transparent text-[var(--lsm-ink-secondary)] font-medium border border-transparent hover:text-[var(--lsm-ink-primary)]'
                "
              >
                <lsm-icon [name]="mode.icon" [size]="16" />
                <span>{{ mode.label }}</span>
              </button>
            }
          </div>

          <lsm-action-button
            variant="secondary"
            icon="content_copy"
            testId="shell-copy-btn"
            [disabled]="copyableLinesCount() === 0"
            (pressed)="copyLines()"
          >
            Copiar
          </lsm-action-button>

          <input
            #importInput
            type="file"
            accept=".log,.txt,text/plain"
            class="hidden"
            data-testid="shell-import-input"
            aria-label="Selecionar arquivo de log para importar"
            (change)="onImportFile($event)"
          />
          <lsm-action-button
            variant="secondary"
            icon="upload_file"
            testId="shell-import-btn"
            (pressed)="openImportPicker()"
          >
            Importar .log
          </lsm-action-button>

          <lsm-action-button
            variant="secondary"
            icon="download"
            testId="shell-export-btn"
            (pressed)="exportLogs()"
          >
            Exportar .log
          </lsm-action-button>

          <lsm-action-button
            variant="danger"
            icon="delete_outline"
            testId="shell-clear-btn"
            (pressed)="clearCurrentLogs()"
          >
            Limpar
          </lsm-action-button>
        </div>
      </header>

      <!-- Abas de instâncias com ponto de status + porta (Modo Individual) -->
      @if (viewMode() === 'single') {
        <div
          role="group"
          aria-label="Selecionar instância"
          class="flex flex-wrap items-center gap-2 shrink-0"
        >
          @for (inst of orderedInstances(); track inst.profile_id) {
            @let isSelected = store.selectedShellProfileId() === inst.profile_id;
            <button
              type="button"
              [attr.data-testid]="'shell-tab-' + inst.profile_id"
              [attr.aria-pressed]="isSelected"
              (click)="selectInstance(inst.profile_id)"
              class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] border text-[13px] inline-flex items-center gap-2 transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--lsm-primary)]"
              [class]="
                isSelected
                  ? 'bg-[var(--lsm-surface)] border-[var(--lsm-primary)] text-[var(--lsm-ink-primary)] font-semibold shadow-xs'
                  : 'bg-[var(--lsm-surface)] border-[var(--lsm-border-subtle)] text-[var(--lsm-ink-secondary)] hover:bg-[var(--lsm-surface-subtle)] hover:text-[var(--lsm-ink-primary)]'
              "
            >
              <span
                class="w-2.5 h-2.5 rounded-full shrink-0"
                [class]="statusDotClass(inst.status)"
                aria-hidden="true"
              ></span>
              <span class="sr-only">{{ statusLabel(inst.status) }}:</span>
              <span class="truncate max-w-[180px]">{{ inst.profile_name }}</span>
              <span class="font-mono-tabular text-xs text-[var(--lsm-ink-secondary)]">
                :{{ inst.port }}
              </span>
            </button>
          }
        </div>
      }

      <!-- Log importado de arquivo (somente leitura, no modo Individual) -->
      @if (importedLog(); as imp) {
        @if (viewMode() === 'single') {
          <div
            data-testid="shell-import-banner"
            class="rounded-[var(--lsm-radius-card)] px-3.5 py-2 bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-subtle)] flex flex-wrap items-center justify-between gap-2 text-xs shrink-0"
          >
            <span class="font-mono-tabular text-[var(--lsm-ink-primary)] truncate">
              Exibindo arquivo importado: {{ imp.name }} · {{ imp.lines.length }} linhas
            </span>
            <lsm-action-button
              variant="secondary"
              icon="close"
              testId="shell-import-close"
              (pressed)="closeImport()"
            >
              Fechar importação
            </lsm-action-button>
          </div>
        }
      }

      <!-- Alertas críticos / contexto -->
      @if (store.unacknowledgedAlerts().length > 0) {
        <app-alert-banner [alerts]="store.unacknowledgedAlerts()" class="shrink-0" />
      }

      <!-- Barra de filtros em 1 linha -->
      <section
        aria-label="Filtros de log"
        class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] px-3.5 py-2.5 flex flex-wrap xl:flex-nowrap items-center gap-2.5 shrink-0"
      >
        <div class="relative flex-1 min-w-[200px]">
          <span
            class="absolute left-2.5 top-1/2 -translate-y-1/2 text-[var(--lsm-ink-secondary)] pointer-events-none flex items-center"
            aria-hidden="true"
          >
            <lsm-icon name="search" [size]="17" />
          </span>
          <input
            type="text"
            [ngModel]="searchText()"
            (ngModelChange)="searchText.set($event)"
            data-testid="shell-filter-input"
            aria-label="Filtrar saída do terminal"
            placeholder="Filtrar saída (ex.: n_ctx, AVISO, slot, AVX)..."
            class="w-full min-h-[36px] pl-8 pr-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-bg)] border border-[var(--lsm-border-control)] text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)] focus:outline-none focus:border-[var(--lsm-primary)]"
          />
        </div>

        <!-- Filtro por nível -->
        <div
          role="group"
          aria-label="Filtrar por nível"
          class="flex items-center gap-1 shrink-0 overflow-x-auto"
        >
          @for (lvl of levelOptions; track lvl.id) {
            <button
              type="button"
              [attr.aria-pressed]="levelFilter() === lvl.id"
              (click)="levelFilter.set(lvl.id)"
              class="min-h-[34px] px-2.5 rounded-[var(--lsm-radius-chip)] border text-xs font-medium transition-colors cursor-pointer whitespace-nowrap focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--lsm-primary)]"
              [class]="
                levelFilter() === lvl.id
                  ? 'bg-[var(--lsm-primary)] text-[var(--lsm-on-primary)] border-transparent font-semibold'
                  : 'bg-[var(--lsm-surface-subtle)] text-[var(--lsm-ink-tertiary)] border-[var(--lsm-border-chip)] hover:bg-[var(--lsm-surface-hover)] hover:text-[var(--lsm-ink-primary)]'
              "
            >
              {{ lvl.label }}
            </button>
          }
        </div>

        <!-- Checkboxes stdout, stderr, horário -->
        <div
          class="flex items-center gap-3 text-xs font-medium text-[var(--lsm-ink-tertiary)] shrink-0 pl-1"
        >
          <label
            class="inline-flex items-center gap-1.5 cursor-pointer select-none whitespace-nowrap"
          >
            <input
              type="checkbox"
              [ngModel]="showStdout()"
              (ngModelChange)="showStdout.set($event)"
              class="w-4 h-4 accent-[var(--lsm-primary)] cursor-pointer"
            />
            <span>stdout</span>
          </label>
          <label
            class="inline-flex items-center gap-1.5 cursor-pointer select-none whitespace-nowrap"
          >
            <input
              type="checkbox"
              [ngModel]="showStderr()"
              (ngModelChange)="showStderr.set($event)"
              class="w-4 h-4 accent-[var(--lsm-primary)] cursor-pointer"
            />
            <span>stderr</span>
          </label>
          <label
            class="inline-flex items-center gap-1.5 cursor-pointer select-none whitespace-nowrap"
          >
            <input
              type="checkbox"
              [ngModel]="showTimestamps()"
              (ngModelChange)="showTimestamps.set($event)"
              class="w-4 h-4 accent-[var(--lsm-primary)] cursor-pointer"
            />
            <span>horário</span>
          </label>
        </div>
      </section>

      <!-- Área do Terminal -->
      @if (viewMode() === 'split') {
        <div data-testid="shell-terminal-output" class="flex-1 min-h-[380px] flex flex-col gap-3">
          @if (splitTargets().length === 0) {
            <lsm-empty-state
              [headingLevel]="2"
              icon="terminal"
              title="Nenhuma instância disponível"
              description="Cadastre ou inicie perfis para comparar a saída em modo Split."
            />
          } @else {
            <div class="grid grid-cols-1 lg:grid-cols-2 gap-3 flex-1 min-h-0">
              @for (inst of splitTargets(); track inst.profile_id; let idx = $index) {
                @let splitLines = filteredFor(inst.profile_id);
                <section
                  [attr.aria-label]="'Logs de ' + inst.profile_name"
                  class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] flex flex-col overflow-hidden min-h-[340px]"
                >
                  <div
                    class="px-3.5 py-2 bg-[var(--lsm-surface-subtle)] border-b border-[var(--lsm-border-subtle)] flex items-center justify-between gap-2 text-xs shrink-0"
                  >
                    <div class="flex items-center gap-2 min-w-0">
                      <span
                        class="w-2.5 h-2.5 rounded-full shrink-0"
                        [class]="statusDotClass(inst.status)"
                        aria-hidden="true"
                      ></span>
                      <span class="font-semibold text-[var(--lsm-ink-primary)] truncate">
                        {{ inst.profile_name }}
                      </span>
                      <span class="font-mono-tabular text-[var(--lsm-ink-secondary)]">
                        :{{ inst.port }}
                      </span>
                    </div>
                    <span class="font-mono-tabular text-[var(--lsm-ink-secondary)] shrink-0">
                      {{ splitLines.length }} {{ splitLines.length === 1 ? 'linha' : 'linhas' }}
                    </span>
                  </div>

                  <div class="relative flex-1 min-h-[280px] bg-[var(--lsm-surface)]">
                    <cdk-virtual-scroll-viewport
                      #splitViewport
                      [itemSize]="viewportItemSize"
                      [minBufferPx]="280"
                      [maxBufferPx]="560"
                      [attr.data-testid]="
                        idx === 0 ? 'shell-viewport' : 'shell-viewport-' + inst.profile_id
                      "
                      tabindex="0"
                      role="log"
                      aria-live="off"
                      [attr.aria-label]="'Saída de logs de ' + inst.profile_name"
                      (scroll)="onViewportScroll($event)"
                      style="position: absolute; inset: 0"
                      class="font-mono-tabular text-xs"
                    >
                      <div
                        *cdkVirtualFor="let line of splitLines; trackBy: trackShellLine"
                        class="h-[28px] px-3 flex items-center gap-2 whitespace-nowrap text-xs leading-[28px]"
                        [class]="lineRowClass(line)"
                      >
                        @if (showTimestamps()) {
                          <span class="text-[var(--lsm-ink-secondary)] shrink-0">
                            [{{ formatTime(line.timestamp_utc) }}]
                          </span>
                        }
                        <span
                          class="uppercase font-semibold shrink-0"
                          [class]="levelTagClass(line)"
                        >
                          [{{ levelBadgeLabel(line) }}]
                        </span>
                        <span class="text-inherit" [attr.title]="line.text">{{ line.text }}</span>
                      </div>
                    </cdk-virtual-scroll-viewport>

                    @if (splitLines.length === 0) {
                      <div
                        class="absolute inset-0 flex items-center justify-center p-6 pointer-events-none"
                      >
                        <p class="m-0 text-xs text-[var(--lsm-ink-secondary)] text-center">
                          Nenhuma saída registrada para {{ inst.profile_name }}.
                        </p>
                      </div>
                    }
                  </div>
                </section>
              }
            </div>
          }

          @if (isPaused()) {
            <footer
              data-testid="shell-paused-footer"
              class="rounded-[var(--lsm-radius-card)] px-3.5 py-2 bg-[var(--lsm-status-warn-bg)] border border-[var(--lsm-status-warn-border)] flex flex-wrap items-center justify-between gap-2 text-xs shrink-0"
            >
              <div class="flex items-center gap-2 text-[var(--lsm-status-warn)] font-medium">
                <lsm-icon name="pause_circle" [size]="17" />
                <span class="font-mono-tabular">
                  Pausado ao rolar · {{ pausedNewLinesCount() }}
                  {{ pausedNewLinesCount() === 1 ? 'linha nova' : 'linhas novas' }}
                </span>
              </div>
              <lsm-action-button
                variant="primary"
                icon="arrow_downward"
                testId="shell-resume-live"
                (pressed)="resumeLive()"
              >
                Voltar ao vivo
              </lsm-action-button>
            </footer>
          }
        </div>
      } @else {
        <section
          data-testid="shell-terminal-output"
          aria-label="Console de saída dos logs"
          class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] flex flex-col overflow-hidden flex-1 min-h-[380px]"
        >
          <!-- Barra superior do terminal -->
          <div
            class="px-3.5 py-2 bg-[var(--lsm-surface-subtle)] border-b border-[var(--lsm-border-subtle)] flex flex-wrap items-center justify-between gap-2 text-xs shrink-0"
          >
            <div class="flex items-center gap-2.5 min-w-0">
              <span class="font-mono-tabular font-medium text-[var(--lsm-primary)] truncate">
                {{
                  viewMode() === 'unified'
                    ? 'multiplex://cluster-stdout-stderr'
                    : 'pipe://' + store.selectedShellProfileId()
                }}
              </span>
              <lsm-status-pill
                [label]="
                  importedLog() && viewMode() === 'single'
                    ? 'Importado'
                    : isPaused()
                      ? 'Pausado'
                      : 'Ao vivo'
                "
                [tone]="isPaused() ? 'warn' : 'active'"
              />
            </div>

            <span class="font-mono-tabular text-[var(--lsm-ink-secondary)]">
              {{ activeLines().length }}
              {{ activeLines().length === 1 ? 'linha exibida' : 'linhas exibidas' }}
            </span>
          </div>

          <!-- Lista virtualizada -->
          <div class="relative flex-1 min-h-[300px] bg-[var(--lsm-surface)]">
            <cdk-virtual-scroll-viewport
              #mainViewport
              [itemSize]="viewportItemSize"
              [minBufferPx]="280"
              [maxBufferPx]="560"
              data-testid="shell-viewport"
              tabindex="0"
              role="log"
              aria-live="off"
              aria-label="Saída de logs do servidor"
              (scroll)="onViewportScroll($event)"
              style="position: absolute; inset: 0"
              class="font-mono-tabular text-xs"
            >
              <div
                *cdkVirtualFor="let line of activeLines(); trackBy: trackShellLine"
                class="h-[28px] px-3.5 flex items-center gap-2 whitespace-nowrap text-xs leading-[28px]"
                [class]="lineRowClass(line)"
              >
                @if (showTimestamps()) {
                  <span class="text-[var(--lsm-ink-secondary)] shrink-0">
                    [{{ formatTime(line.timestamp_utc) }}]
                  </span>
                }
                @if (viewMode() === 'unified') {
                  <span class="text-[var(--lsm-primary)] font-medium shrink-0">
                    [{{ instanceName(line.profile_id) }}]
                  </span>
                }
                <span class="uppercase font-semibold shrink-0" [class]="levelTagClass(line)">
                  [{{ levelBadgeLabel(line) }}]
                </span>
                <span class="text-inherit" [attr.title]="line.text">{{ line.text }}</span>
              </div>
            </cdk-virtual-scroll-viewport>

            @if (activeLines().length === 0) {
              <div class="absolute inset-0 flex items-center justify-center p-6">
                <div class="max-w-md w-full">
                  <lsm-empty-state
                    [headingLevel]="2"
                    icon="terminal"
                    title="Nenhuma linha exibida"
                    description="Aguardando saída do servidor. Inicie uma instância ou ajuste os filtros acima."
                  />
                </div>
              </div>
            }
          </div>

          <!-- Rodapé de pausa ao rolar -->
          @if (isPaused()) {
            <footer
              data-testid="shell-paused-footer"
              class="px-3.5 py-2 bg-[var(--lsm-status-warn-bg)] border-t border-[var(--lsm-status-warn-border)] flex flex-wrap items-center justify-between gap-2 text-xs shrink-0"
            >
              <div class="flex items-center gap-2 text-[var(--lsm-status-warn)] font-medium">
                <lsm-icon name="pause_circle" [size]="17" />
                <span class="font-mono-tabular">
                  Pausado ao rolar · {{ pausedNewLinesCount() }}
                  {{ pausedNewLinesCount() === 1 ? 'linha nova' : 'linhas novas' }}
                </span>
              </div>
              <lsm-action-button
                variant="primary"
                icon="arrow_downward"
                testId="shell-resume-live"
                (pressed)="resumeLive()"
              >
                Voltar ao vivo
              </lsm-action-button>
            </footer>
          }
        </section>
      }
    </div>
  `,
})
export class ShellViewComponent implements OnInit {
  readonly store = inject(InstancesStore);
  private readonly api = inject(TauriClientService);
  private readonly destroyRef = inject(DestroyRef);

  private readonly mainViewport = viewChild<CdkVirtualScrollViewport>('mainViewport');
  private readonly splitViewports = viewChildren<CdkVirtualScrollViewport>('splitViewport');

  /** Inputs opcionais para inicialização controlada. */
  readonly initialViewMode = input<ShellViewMode>('single');
  readonly initialPaused = input<boolean>(false);
  readonly initialPausedNewLines = input<number>(0);

  readonly viewportItemSize = VIEWPORT_ITEM_SIZE_PX;

  readonly viewMode = linkedSignal<ShellViewMode>(() => this.initialViewMode());
  readonly isPaused = linkedSignal<boolean>(() => this.initialPaused());
  readonly pausedNewLinesCount = linkedSignal<number>(() => this.initialPausedNewLines());

  readonly searchText = signal<string>('');
  readonly levelFilter = signal<LevelFilter>('all');
  readonly showStdout = signal<boolean>(true);
  readonly showStderr = signal<boolean>(true);
  readonly showTimestamps = signal<boolean>(true);

  readonly viewModeOptions: { id: ShellViewMode; label: string; testId: string; icon: string }[] = [
    { id: 'single', label: 'Individual', testId: 'shell-mode-single', icon: 'web_asset' },
    { id: 'split', label: 'Split', testId: 'shell-mode-split', icon: 'vertical_split' },
    { id: 'unified', label: 'Unificada', testId: 'shell-mode-unified', icon: 'view_stream' },
  ];

  readonly levelOptions: { id: LevelFilter; label: string }[] = [
    { id: 'all', label: 'Todos' },
    { id: 'error', label: 'Erros' },
    { id: 'warn', label: 'Avisos' },
    { id: 'info', label: 'Info' },
    { id: 'debug', label: 'Debug' },
  ];

  readonly orderedInstances = computed(() =>
    typeof this.store.sortedInstances === 'function'
      ? this.store.sortedInstances()
      : this.store.instances(),
  );

  readonly splitTargets = computed(() => {
    const ordered = this.orderedInstances();
    const busy = ordered.filter((i) => i.status !== 'stopped');
    return busy.length > 0 ? busy : ordered.slice(0, 2);
  });

  /** Log carregado de arquivo; quando definido, substitui o buffer ao vivo no modo Individual. */
  readonly importedLog = signal<{ name: string; lines: ShellLine[] } | null>(null);

  private readonly importInput = viewChild<ElementRef<HTMLInputElement>>('importInput');

  readonly activeLines = computed(() => {
    const buffers = this.store.shellBuffers();
    const imported = this.importedLog();
    const raw =
      this.viewMode() === 'unified'
        ? Object.values(buffers)
            .flat()
            .sort((a, b) => a.timestamp_utc.localeCompare(b.timestamp_utc))
        : this.viewMode() === 'single' && imported
          ? imported.lines
          : (buffers[this.store.selectedShellProfileId()] ?? []);

    return filterShellLines(
      raw,
      this.searchText(),
      this.levelFilter(),
      this.showStdout(),
      this.showStderr(),
    );
  });

  readonly copyableLinesCount = computed(() => {
    if (this.viewMode() === 'split') {
      return this.splitTargets().reduce(
        (sum, inst) => sum + this.filteredFor(inst.profile_id).length,
        0,
      );
    }
    return this.activeLines().length;
  });

  private readonly rawObservedCount = computed(() => {
    const mode = this.viewMode();
    const buffers = this.store.shellBuffers();
    if (mode === 'unified') {
      return Object.values(buffers).reduce((sum, list) => sum + list.length, 0);
    }
    if (mode === 'split') {
      return this.splitTargets().reduce(
        (sum, inst) => sum + (buffers[inst.profile_id]?.length ?? 0),
        0,
      );
    }
    return (buffers[this.store.selectedShellProfileId()] ?? []).length;
  });

  private lastContextKey = '';
  private lastRawCount = 0;
  private scrollRafId: number | null = null;
  private programmaticScroll = false;

  constructor() {
    effect(() => {
      const mode = this.viewMode();
      const contextKey = mode === 'single' ? `single:${this.store.selectedShellProfileId()}` : mode;
      const rawCount = this.rawObservedCount();
      // Rastreia linhas filtradas visíveis para reposicionar o scroll após atualizações
      const visibleCount =
        mode === 'split'
          ? this.splitTargets().reduce(
              (sum, inst) => sum + this.filteredFor(inst.profile_id).length,
              0,
            )
          : this.activeLines().length;

      if (contextKey !== this.lastContextKey) {
        this.lastContextKey = contextKey;
        this.lastRawCount = rawCount;
        if (!this.isPaused() && visibleCount > 0) {
          this.scheduleScrollToBottom();
        }
        return;
      }

      const delta = rawCount - this.lastRawCount;
      this.lastRawCount = rawCount;

      if (this.isPaused()) {
        if (delta > 0) {
          this.pausedNewLinesCount.update((count) => count + delta);
        }
      } else if (visibleCount > 0) {
        this.scheduleScrollToBottom();
      }
    });

    this.destroyRef.onDestroy(() => {
      if (this.scrollRafId !== null && typeof globalThis.cancelAnimationFrame === 'function') {
        globalThis.cancelAnimationFrame(this.scrollRafId);
        this.scrollRafId = null;
      }
    });
  }

  ngOnInit(): void {
    void this.store.loadShellHistory(this.store.selectedShellProfileId());
  }

  selectViewMode(mode: ShellViewMode): void {
    this.viewMode.set(mode);
    this.isPaused.set(false);
    this.pausedNewLinesCount.set(0);
    this.scheduleScrollToBottom();
  }

  selectInstance(profileId: string): void {
    this.store.selectedShellProfileId.set(profileId);
    this.isPaused.set(false);
    this.pausedNewLinesCount.set(0);
    void this.store.loadShellHistory(profileId);
    this.scheduleScrollToBottom();
  }

  openImportPicker(): void {
    this.importInput()?.nativeElement.click();
  }

  async onImportFile(event: Event): Promise<void> {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    try {
      const content = await file.text();
      const lines = parseShellLog(content, this.store.selectedShellProfileId());
      this.importedLog.set({ name: file.name, lines });
      this.viewMode.set('single');
      this.isPaused.set(false);
      this.pausedNewLinesCount.set(0);
      this.scheduleScrollToBottom();
      this.store.showToast(`Log importado: ${lines.length} linhas.`);
    } catch (err) {
      this.store.handleError(err);
    } finally {
      input.value = '';
    }
  }

  closeImport(): void {
    this.importedLog.set(null);
    this.isPaused.set(false);
    this.pausedNewLinesCount.set(0);
    this.scheduleScrollToBottom();
  }

  resumeLive(): void {
    this.isPaused.set(false);
    this.pausedNewLinesCount.set(0);
    this.scheduleScrollToBottom();
  }

  onViewportScroll(event: Event): void {
    if (this.programmaticScroll) {
      return;
    }
    const el = event.target as HTMLElement | null;
    if (!el || el.scrollHeight <= el.clientHeight + 4) {
      return;
    }
    const distFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
    if (distFromBottom > SCROLL_PAUSE_THRESHOLD_PX) {
      if (!this.isPaused()) {
        this.isPaused.set(true);
      }
    } else if (distFromBottom <= SCROLL_RESUME_THRESHOLD_PX && this.isPaused()) {
      this.isPaused.set(false);
      this.pausedNewLinesCount.set(0);
    }
  }

  trackShellLine(_index: number, line: ShellLine): string {
    return `${line.profile_id}-${line.seq}`;
  }

  filteredFor(profileId: string): ShellLine[] {
    const raw = this.store.shellBuffers()[profileId] ?? [];
    return filterShellLines(
      raw,
      this.searchText(),
      this.levelFilter(),
      this.showStdout(),
      this.showStderr(),
    );
  }

  instanceName(profileId: string): string {
    return this.store.profiles().find((p) => p.id === profileId)?.name ?? profileId;
  }

  formatTime(iso: string): string {
    const d = new Date(iso);
    return Number.isNaN(d.getTime()) ? iso : d.toLocaleTimeString('pt-BR');
  }

  statusDotClass(status: InstanceStatus): string {
    switch (status) {
      case 'active':
        return 'bg-[var(--lsm-status-active)]';
      case 'starting':
      case 'restarting':
        return 'bg-[var(--lsm-status-starting)] ring-2 ring-[var(--lsm-border-control)]';
      case 'error':
        return 'bg-[var(--lsm-status-error)]';
      case 'stopping':
        return 'bg-[var(--lsm-status-stopping)]';
      case 'stopped':
      default:
        return 'border-2 border-[var(--lsm-status-stopped)] bg-transparent';
    }
  }

  statusLabel(status: InstanceStatus): string {
    return STATUS_LABELS[status] ?? status;
  }

  lineRowClass(line: ShellLine): string {
    if (line.error_category === 'context_limit_exceeded' || line.level === 'error') {
      return 'bg-[var(--lsm-status-error-bg)] border-l-2 border-[var(--lsm-status-error)] text-[var(--lsm-ink-primary)]';
    }
    if (line.level === 'warn') {
      return 'bg-[var(--lsm-status-warn-bg)] border-l-2 border-[var(--lsm-status-warn)] text-[var(--lsm-ink-primary)]';
    }
    if (line.level === 'debug') {
      return 'text-[var(--lsm-ink-secondary)] hover:bg-[var(--lsm-surface-subtle)]/70';
    }
    return 'text-[var(--lsm-ink-primary)] hover:bg-[var(--lsm-surface-subtle)]/70';
  }

  levelTagClass(line: ShellLine): string {
    if (line.error_category === 'context_limit_exceeded' || line.level === 'error') {
      return 'text-[var(--lsm-status-error)]';
    }
    if (line.level === 'warn') {
      return 'text-[var(--lsm-status-warn)]';
    }
    if (line.level === 'debug') {
      return 'text-[var(--lsm-primary)]';
    }
    return 'text-[var(--lsm-status-active)]';
  }

  levelBadgeLabel(line: ShellLine): string {
    if (line.error_category === 'context_limit_exceeded') {
      return 'ERRO · CONTEXT_LIMIT_EXCEEDED';
    }
    return LEVEL_LABELS[line.level] ?? line.level.toUpperCase();
  }

  async copyLines(): Promise<void> {
    const linesToCopy =
      this.viewMode() === 'split'
        ? this.splitTargets().flatMap((inst) => this.filteredFor(inst.profile_id))
        : this.activeLines();
    if (linesToCopy.length === 0) return;

    const txt = linesToCopy
      .map((l) => `[${l.timestamp_utc}] [${l.stream}] [${this.levelBadgeLabel(l)}] ${l.text}`)
      .join('\n');
    await navigator.clipboard.writeText(txt);
    this.store.showToast('Conteúdo da shell copiado.');
  }

  async exportLogs(): Promise<void> {
    const pid = this.store.selectedShellProfileId();
    const target = await this.api.pickSaveFile(
      'Exportar logs da shell',
      `${pid}.log`,
      ['log', 'txt'],
      'Arquivos de log',
    );
    if (!target) return;
    try {
      await this.api.exportShellLogs(pid, target);
      this.store.showToast('Logs exportados com sucesso.');
    } catch (err) {
      this.store.handleError(err);
    }
  }

  async clearCurrentLogs(): Promise<void> {
    const ids =
      this.viewMode() === 'unified'
        ? this.orderedInstances().map((i) => i.profile_id)
        : [this.store.selectedShellProfileId()];

    try {
      for (const pid of ids) {
        await this.api.clearShellHistory(pid);
        if (typeof this.store.clearShellBuffer === 'function') {
          this.store.clearShellBuffer(pid);
        } else {
          this.store.shellBuffers.update((m) => ({ ...m, [pid]: [] }));
        }
      }
      this.isPaused.set(false);
      this.pausedNewLinesCount.set(0);
    } catch (err) {
      this.store.handleError(err);
    }
  }

  private scheduleScrollToBottom(): void {
    if (typeof globalThis.requestAnimationFrame !== 'function') {
      this.scrollToBottomNow();
      return;
    }
    if (this.scrollRafId !== null) {
      return;
    }
    this.scrollRafId = globalThis.requestAnimationFrame(() => {
      this.scrollRafId = null;
      this.scrollToBottomNow();
    });
  }

  private scrollToBottomNow(): void {
    this.programmaticScroll = true;
    try {
      const mainVp = this.mainViewport();
      if (mainVp) {
        mainVp.checkViewportSize();
        mainVp.scrollTo({ bottom: 0 });
      }
      for (const vp of this.splitViewports()) {
        vp.checkViewportSize();
        vp.scrollTo({ bottom: 0 });
      }
    } finally {
      if (typeof globalThis.requestAnimationFrame === 'function') {
        globalThis.requestAnimationFrame(() => {
          this.programmaticScroll = false;
        });
      } else {
        this.programmaticScroll = false;
      }
    }
  }
}
