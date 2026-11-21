import { Component, computed, inject, OnInit, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { InstancesStore } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import { LogLevel, ShellLine } from '../types/ipc';
import { AlertBannerComponent } from './alert-banner.component';

export type ShellViewMode = 'single' | 'split' | 'unified';
export type LevelFilter = 'all' | LogLevel;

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

@Component({
  selector: 'app-shell-view',
  standalone: true,
  imports: [FormsModule, AlertBannerComponent],
  template: `
    <div class="flex flex-col gap-4 h-full" data-testid="shell-view">
      <!-- Top Header & View Modes -->
      <div class="flex flex-col lg:flex-row lg:items-center justify-between gap-3">
        <div>
          <h1 class="text-2xl font-semibold text-[#dae2fd] tracking-tight">
            Shell & Logs do Sistema
          </h1>
          <p class="text-xs text-[#bdc8d1]">
            Saída stdout/stderr somente leitura em tempo real por servidor, modo Split ou fluxo unificado.
          </p>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <div class="inline-flex rounded-lg bg-[#131b2e] border border-white/10 p-0.5">
            <button
              type="button"
              (click)="viewMode.set('single')"
              class="px-2.5 py-1 rounded-md text-xs cursor-pointer"
              [class]="viewMode() === 'single' ? 'bg-[#222a3d] text-[#8ed5ff] font-semibold' : 'text-[#bdc8d1]'"
            >
              Aba Individual
            </button>
            <button
              type="button"
              (click)="viewMode.set('split')"
              class="px-2.5 py-1 rounded-md text-xs cursor-pointer"
              [class]="viewMode() === 'split' ? 'bg-[#222a3d] text-[#8ed5ff] font-semibold' : 'text-[#bdc8d1]'"
            >
              Modo Split
            </button>
            <button
              type="button"
              (click)="viewMode.set('unified')"
              class="px-2.5 py-1 rounded-md text-xs cursor-pointer"
              [class]="viewMode() === 'unified' ? 'bg-[#222a3d] text-[#8ed5ff] font-semibold' : 'text-[#bdc8d1]'"
            >
              Visão Unificada
            </button>
          </div>

          <button
            type="button"
            (click)="autoScroll.set(!autoScroll())"
            class="px-2.5 py-1.5 rounded-lg border border-white/10 text-xs font-mono-tabular cursor-pointer"
            [class]="autoScroll() ? 'bg-[#30c88f]/20 text-[#56e5a9]' : 'bg-[#131b2e] text-[#87929a]'"
          >
            AUTOSCROLL {{ autoScroll() ? 'ON' : 'OFF' }}
          </button>
          <button
            type="button"
            (click)="copyLines()"
            class="px-2.5 py-1.5 rounded-lg bg-[#171f33] hover:bg-[#222a3d] border border-white/10 text-xs text-[#dae2fd] cursor-pointer"
          >
            Copiar
          </button>
          <button
            type="button"
            (click)="exportLogs()"
            class="px-2.5 py-1.5 rounded-lg bg-[#171f33] hover:bg-[#222a3d] border border-white/10 text-xs text-[#dae2fd] cursor-pointer"
          >
            Exportar .log
          </button>
          <button
            type="button"
            (click)="clearCurrentLogs()"
            class="px-2.5 py-1.5 rounded-lg bg-[#171f33] hover:bg-[#93000a]/50 border border-white/10 text-xs text-[#ffb4ab] cursor-pointer"
          >
            Limpar
          </button>
        </div>
      </div>

      <!-- Instance Selector Tabs (for single mode) -->
      @if (viewMode() === 'single') {
        <div class="flex flex-wrap items-center gap-2">
          @for (inst of store.instances(); track inst.profile_id) {
            <button
              type="button"
              (click)="selectInstance(inst.profile_id)"
              class="px-3 py-1.5 rounded-lg border text-xs flex items-center gap-2 cursor-pointer"
              [class]="
                store.selectedShellProfileId() === inst.profile_id
                  ? 'bg-[#222a3d] border-[#38bdf8]/50 text-[#dae2fd] font-semibold'
                  : 'bg-[#131b2e] border-white/10 text-[#bdc8d1] hover:bg-[#171f33]'
              "
            >
              <span
                class="w-2 h-2 rounded-full"
                [class]="
                  inst.status === 'active'
                    ? 'bg-[#56e5a9]'
                    : inst.status === 'error'
                      ? 'bg-[#ef4444]'
                      : 'bg-[#87929a]'
                "
              ></span>
              <span>{{ inst.profile_name }} :{{ inst.port }}</span>
              @if (inst.processing_mode === 'cpu_only') {
                <span class="font-mono-tabular text-[10px] px-1 rounded bg-[#3131c0]/60 text-[#c0c1ff]">CPU</span>
              }
            </button>
          }
        </div>
      }

      <!-- Context / Critical Alerts -->
      @if (store.unacknowledgedAlerts().length > 0) {
        <app-alert-banner [alerts]="store.unacknowledgedAlerts()" />
      }

      <!-- Search & Filter Bar -->
      <div class="flex flex-col lg:flex-row lg:items-center justify-between gap-2.5 bg-[#131b2e] border border-white/10 rounded-xl p-3">
        <div class="flex flex-wrap items-center gap-2 flex-1">
          <input
            type="text"
            [(ngModel)]="searchText"
            data-testid="shell-search-input"
            placeholder="Filtrar saída (ex.: n_ctx, error, slot, AVX)..."
            class="flex-1 min-w-[220px] px-3 py-1.5 rounded-lg bg-[#060e20] border border-white/10 text-xs text-[#dae2fd] placeholder:text-[#87929a] focus:outline-none focus:border-[#38bdf8]"
          />
          <div class="flex flex-wrap items-center gap-1">
            @for (lvl of levelOptions; track lvl.id) {
              <button
                type="button"
                (click)="levelFilter.set(lvl.id)"
                class="px-2.5 py-1 rounded text-[11px] font-mono-tabular cursor-pointer"
                [class]="
                  levelFilter() === lvl.id
                    ? 'bg-[#38bdf8] text-[#00354a] font-semibold'
                    : 'bg-[#171f33] text-[#bdc8d1] hover:bg-[#222a3d]'
                "
              >
                {{ lvl.label }}
              </button>
            }
          </div>
        </div>

        <div class="flex items-center gap-3 text-xs text-[#bdc8d1] font-mono-tabular">
          <label class="inline-flex items-center gap-1.5 cursor-pointer">
            <input type="checkbox" [(ngModel)]="showStdout" class="accent-[#38bdf8]" />
            stdout
          </label>
          <label class="inline-flex items-center gap-1.5 cursor-pointer">
            <input type="checkbox" [(ngModel)]="showStderr" class="accent-[#38bdf8]" />
            stderr
          </label>
          <label class="inline-flex items-center gap-1.5 cursor-pointer">
            <input type="checkbox" [(ngModel)]="showTimestamps" class="accent-[#38bdf8]" />
            timestamps
          </label>
        </div>
      </div>

      <!-- Terminal Content -->
      @if (viewMode() === 'split') {
        <div class="grid grid-cols-1 lg:grid-cols-2 gap-3 flex-1 min-h-[380px]">
          @for (inst of splitTargets(); track inst.profile_id) {
            <div class="terminal-canvas rounded-xl flex flex-col overflow-hidden min-h-[320px]">
              <div class="px-3 py-2 bg-[#131b2e] border-b border-white/10 flex items-center justify-between text-[11px] font-mono-tabular">
                <span class="text-[#8ed5ff] font-semibold">{{ inst.profile_name }} (:{{ inst.port }})</span>
                <span class="text-[#87929a]">{{ filteredFor(inst.profile_id).length }} linhas</span>
              </div>
              <div class="p-3 overflow-y-auto flex-1 font-mono-tabular text-[11px] leading-relaxed space-y-1">
                @for (line of filteredFor(inst.profile_id); track line.seq) {
                  <div class="px-1.5 py-0.5 rounded" [class]="lineRowClass(line)">
                    @if (showTimestamps()) {
                      <span class="text-[#87929a] mr-2">[{{ formatTime(line.timestamp_utc) }}]</span>
                    }
                    <span class="uppercase mr-2 font-semibold" [class]="levelTagClass(line)">[{{ line.level }}]</span>
                    <span class="break-all">{{ line.text }}</span>
                  </div>
                } @empty {
                  <div class="text-[#87929a] italic">Nenhuma saída registrada para esta instância.</div>
                }
              </div>
            </div>
          }
        </div>
      } @else {
        <div
          data-testid="shell-terminal-output"
          class="terminal-canvas rounded-xl flex flex-col overflow-hidden flex-1 min-h-[400px]"
        >
          <div class="px-3 py-2 bg-[#131b2e] border-b border-white/10 flex items-center justify-between text-[11px] font-mono-tabular">
            <span class="text-[#56e5a9]">
              {{
                viewMode() === 'unified'
                  ? 'multiplex://cluster-stdout-stderr'
                  : 'pipe://' + store.selectedShellProfileId()
              }}
            </span>
            <span class="text-[#87929a]">{{ activeLines().length }} linha(s) exibida(s)</span>
          </div>
          <div class="p-3 overflow-y-auto flex-1 font-mono-tabular text-[11.5px] leading-relaxed space-y-1">
            @for (line of activeLines(); track line.profile_id + '-' + line.seq) {
              <div class="px-2 py-0.5 rounded" [class]="lineRowClass(line)">
                @if (showTimestamps()) {
                  <span class="text-[#87929a] mr-2">[{{ formatTime(line.timestamp_utc) }}]</span>
                }
                @if (viewMode() === 'unified') {
                  <span class="text-[#c0c1ff] mr-2">[{{ instanceName(line.profile_id) }}]</span>
                }
                <span class="uppercase mr-2 font-semibold" [class]="levelTagClass(line)">
                  [{{ line.error_category === 'context_limit_exceeded' ? 'CONTEXT_LIMIT_EXCEEDED' : line.level }}]
                </span>
                <span class="break-all">{{ line.text }}</span>
              </div>
            } @empty {
              <div class="text-[#87929a] italic">
                Aguardando saída do servidor... Inicie uma instância para visualizar stdout/stderr em tempo real.
              </div>
            }
          </div>
        </div>
      }
    </div>
  `,
})
export class ShellViewComponent implements OnInit {
  readonly store = inject(InstancesStore);
  private readonly api = inject(TauriClientService);

  readonly viewMode = signal<ShellViewMode>('single');
  readonly autoScroll = signal<boolean>(true);
  readonly searchText = signal<string>('');
  readonly levelFilter = signal<LevelFilter>('all');
  readonly showStdout = signal<boolean>(true);
  readonly showStderr = signal<boolean>(true);
  readonly showTimestamps = signal<boolean>(true);

  readonly levelOptions: { id: LevelFilter; label: string }[] = [
    { id: 'all', label: 'Todos' },
    { id: 'error', label: 'Erros' },
    { id: 'warn', label: 'Avisos' },
    { id: 'info', label: 'Info' },
    { id: 'debug', label: 'Debug' },
  ];

  readonly splitTargets = computed(() => {
    const busy = this.store.instances().filter((i) => i.status !== 'stopped');
    return busy.length > 0 ? busy : this.store.instances().slice(0, 2);
  });

  readonly activeLines = computed(() => {
    const buffers = this.store.shellBuffers();
    const raw =
      this.viewMode() === 'unified'
        ? Object.values(buffers)
            .flat()
            .sort((a, b) => a.timestamp_utc.localeCompare(b.timestamp_utc))
        : (buffers[this.store.selectedShellProfileId()] ?? []);

    return filterShellLines(
      raw,
      this.searchText(),
      this.levelFilter(),
      this.showStdout(),
      this.showStderr(),
    );
  });

  ngOnInit(): void {
    void this.store.loadShellHistory(this.store.selectedShellProfileId());
  }

  selectInstance(profileId: string): void {
    this.store.selectedShellProfileId.set(profileId);
    void this.store.loadShellHistory(profileId);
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

  lineRowClass(line: ShellLine): string {
    if (line.error_category === 'context_limit_exceeded') {
      return 'bg-[#93000a]/60 border border-[#ef4444]/60 text-[#ffdad6]';
    }
    if (line.level === 'error') {
      return 'bg-[#93000a]/25 text-[#ffb4ab]';
    }
    if (line.level === 'warn') {
      return 'bg-[#f59e0b]/10 text-[#fcd34d]';
    }
    return 'text-[#bdc8d1]';
  }

  levelTagClass(line: ShellLine): string {
    if (line.error_category === 'context_limit_exceeded' || line.level === 'error') {
      return 'text-[#ffb4ab]';
    }
    if (line.level === 'warn') return 'text-[#f59e0b]';
    if (line.level === 'debug') return 'text-[#c0c1ff]';
    return 'text-[#56e5a9]';
  }

  async copyLines(): Promise<void> {
    const txt = this.activeLines()
      .map((l) => `[${l.timestamp_utc}] [${l.stream}] [${l.level}] ${l.text}`)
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
    try {
      await this.api.clearShellHistory(this.store.selectedShellProfileId());
      this.store.shellBuffers.update((m) => ({
        ...m,
        [this.store.selectedShellProfileId()]: [],
      }));
    } catch (err) {
      this.store.handleError(err);
    }
  }
}
