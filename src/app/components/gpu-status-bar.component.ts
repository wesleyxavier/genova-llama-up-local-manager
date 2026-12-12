import { ChangeDetectionStrategy, Component, computed, inject, input } from '@angular/core';
import { InstancesStore } from '../services/instances.store';
import {
  AppSettings,
  InstanceMemoryUsage,
  InstanceState,
  InstanceStatus,
  ProcessingMode,
  VramStatusResponse,
} from '../types/ipc';
import { IconComponent } from '../ui/icon.component';
import { MetricBarComponent, MetricBarSegment } from '../ui/metric-bar.component';
import { StatusPillComponent } from '../ui/status-pill.component';

const GIB = 1024 ** 3;
const DEFAULT_RESERVE_BYTES = 2 * GIB;

const VRAM_SEGMENT_TOKENS = [
  '--lsm-primary',
  '--lsm-status-active',
  '--lsm-accent-ram',
  '--lsm-status-warn',
  '--lsm-primary-hover',
] as const;

const RAM_SEGMENT_TOKENS = [
  '--lsm-accent-ram',
  '--lsm-primary',
  '--lsm-status-active',
  '--lsm-status-warn',
  '--lsm-ink-tertiary',
] as const;

interface ActivePortChip {
  profileId: string;
  profileName: string;
  port: number;
  pid: number | null;
  status: InstanceStatus;
  modeLabel: string | null;
}

function formatModeLabel(mode: ProcessingMode): string {
  switch (mode) {
    case 'cpu_only':
      return 'CPU';
    case 'hybrid':
      return 'Híbrido';
    default:
      return 'GPU';
  }
}

/**
 * Cabeçalho de telemetria de hardware da tela Instâncias (GPU, VRAM/RAM segmentadas e portas ativas).
 */
@Component({
  selector: 'app-gpu-status-bar',
  standalone: true,
  imports: [IconComponent, MetricBarComponent, StatusPillComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    class: 'block w-full',
  },
  template: `
    <section
      data-testid="gpu-status-bar"
      aria-label="Status de GPU, memória e portas ativas"
      class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-4 flex flex-col gap-3.5"
    >
      <!-- Cabeçalho GPU + Nota de Reserva -->
      <div class="flex flex-wrap items-start justify-between gap-3">
        @if (vram(); as gpu) {
          <div class="flex flex-wrap items-center gap-2 min-w-0">
            <span
              class="w-8 h-8 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface-subtle)] text-[var(--lsm-primary)] inline-flex items-center justify-center shrink-0"
              aria-hidden="true"
            >
              <lsm-icon name="memory" [size]="18" />
            </span>

            <h2 class="m-0 text-sm font-semibold text-[var(--lsm-ink-primary)] truncate">
              {{ gpu.gpu_name }}
            </h2>

            <span
              class="font-mono-tabular text-xs font-medium px-2 py-0.5 rounded-[var(--lsm-radius-chip)] bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-chip)] text-[var(--lsm-ink-tertiary)]"
            >
              {{ totalGb() }} GB VRAM
            </span>

            @if (gpu.gpu_temperature_c !== null) {
              <span
                class="inline-flex items-center gap-1 font-mono-tabular text-xs font-medium px-2 py-0.5 rounded-[var(--lsm-radius-chip)] border"
                [class]="tempChipClasses(gpu.gpu_temperature_c)"
                [attr.aria-label]="
                  'Temperatura da GPU: ' + gpu.gpu_temperature_c + ' graus Celsius'
                "
              >
                <lsm-icon name="thermostat" [size]="14" />
                <span>{{ gpu.gpu_temperature_c }}°C</span>
              </span>
            }

            @if (gpu.driver_version) {
              <span
                class="font-mono-tabular text-xs px-2 py-0.5 rounded-[var(--lsm-radius-chip)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-chip)] text-[var(--lsm-ink-secondary)]"
              >
                Driver {{ gpu.driver_version }}
              </span>
            }
          </div>
        } @else {
          <div class="flex flex-col gap-1.5 min-w-0">
            <div class="flex flex-wrap items-center gap-2">
              <lsm-status-pill label="Leitura de VRAM indisponível" tone="warn" icon="warning" />
            </div>
            <p class="m-0 text-xs text-[var(--lsm-ink-secondary)]">
              {{
                resolvedVramStatus()?.vram_error ??
                  'GPU NVIDIA não detectada. Perfis GPU e Híbrido exibem aviso sem bloquear a ativação.'
              }}
            </p>
          </div>
        }

        <!-- Nota de Reserva (aviso, não bloqueia) -->
        <div class="flex items-center shrink-0">
          @if (vram() && isLowHeadroom()) {
            <lsm-status-pill
              [label]="'Pouca VRAM livre · reserva ' + reserveGb() + ' GB (aviso, não bloqueia)'"
              tone="warn"
              icon="warning"
            />
          } @else {
            <span
              class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-[var(--lsm-radius-chip)] bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-chip)] text-xs text-[var(--lsm-ink-secondary)]"
            >
              <lsm-icon name="info" [size]="14" class="text-[var(--lsm-primary)]" />
              <span>
                @if (vram()) {
                  Livre
                  <strong class="font-mono-tabular font-semibold text-[var(--lsm-ink-primary)]">
                    {{ freeGb() }} GB
                  </strong>
                  ·
                }
                reserva
                <span class="font-mono-tabular font-medium text-[var(--lsm-ink-tertiary)]">
                  {{ reserveGb() }} GB
                </span>
                (aviso, não bloqueia)
              </span>
            </span>
          }
        </div>
      </div>

      <!-- Barras Segmentadas (VRAM + RAM) -->
      <div class="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <div
          data-testid="vram-bar"
          class="rounded-[var(--lsm-radius-control)] bg-[var(--lsm-bg)] border border-[var(--lsm-border-subtle)] p-3"
        >
          @if (vram()) {
            <lsm-metric-bar
              label="VRAM"
              [totalLabel]="usedGb() + ' / ' + totalGb() + ' GB'"
              [segments]="vramSegments()"
            />
          } @else {
            <div class="flex flex-col gap-1">
              <div class="flex items-baseline justify-between gap-2 text-xs">
                <span class="font-medium text-[var(--lsm-ink-primary)]">VRAM</span>
                <span class="font-mono-tabular text-[var(--lsm-ink-secondary)]">Indisponível</span>
              </div>
              <p class="m-0 text-xs text-[var(--lsm-ink-secondary)]">
                Sem telemetria NVML ativa. Perfis Somente CPU operam normalmente via RAM.
              </p>
            </div>
          }
        </div>

        <div
          data-testid="ram-bar"
          class="rounded-[var(--lsm-radius-control)] bg-[var(--lsm-bg)] border border-[var(--lsm-border-subtle)] p-3"
        >
          @if (hostStats()) {
            <lsm-metric-bar
              label="RAM do Sistema"
              [totalLabel]="ramUsedGb() + ' / ' + ramTotalGb() + ' GB'"
              [segments]="ramSegments()"
            />
          } @else {
            <div class="flex items-baseline justify-between gap-2 text-xs">
              <span class="font-medium text-[var(--lsm-ink-primary)]">RAM do Sistema</span>
              <span class="font-mono-tabular text-[var(--lsm-ink-secondary)]"
                >Aguardando leitura</span
              >
            </div>
          }
        </div>
      </div>

      <!-- Chips de Portas Ativas -->
      <div
        class="pt-3 border-t border-[var(--lsm-border-subtle)] flex flex-wrap items-center justify-between gap-2"
      >
        <div
          data-testid="port-pool"
          aria-label="Portas ativas"
          class="flex flex-wrap items-center gap-1.5"
        >
          <span class="text-xs font-medium text-[var(--lsm-ink-secondary)] mr-1">Portas:</span>

          @if (activePortChips().length === 0) {
            <span
              class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-[var(--lsm-radius-chip)] bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-chip)] text-xs text-[var(--lsm-ink-secondary)]"
            >
              <span
                class="w-2 h-2 rounded-full border-2 border-[var(--lsm-status-stopped)] bg-transparent shrink-0"
                aria-hidden="true"
              ></span>
              Nenhuma instância ativa
            </span>
          } @else {
            @for (chip of activePortChips(); track chip.profileId) {
              <span
                class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-[var(--lsm-radius-chip)] border text-xs font-medium leading-none"
                [class]="portChipClasses(chip.status)"
              >
                @if (chip.status === 'restarting') {
                  <lsm-icon name="refresh" [size]="13" />
                } @else {
                  <span
                    class="w-2 h-2 rounded-full shrink-0"
                    [class]="portDotClass(chip.status)"
                    aria-hidden="true"
                  ></span>
                }
                <span class="font-mono-tabular">:{{ chip.port }}</span>
                <span>{{ chip.profileName }}</span>
                @if (chip.modeLabel) {
                  <span class="text-[var(--lsm-ink-secondary)] font-normal">
                    · {{ chip.modeLabel }}
                  </span>
                }
                @if (chip.pid) {
                  <span class="font-mono-tabular text-[var(--lsm-ink-secondary)] font-normal">
                    · PID {{ chip.pid }}
                  </span>
                }
              </span>
            }
          }
        </div>

        @if (hostStats(); as host) {
          <span class="font-mono-tabular text-xs text-[var(--lsm-ink-secondary)]">
            {{ host.cpu_logical_cores }} threads lógicas · 127.0.0.1
          </span>
        }
      </div>
    </section>
  `,
})
export class GpuStatusBarComponent {
  private readonly store = inject(InstancesStore, { optional: true });

  /** Override opcional para Storybook e testes isolados; quando omitido, lê `InstancesStore`. */
  readonly vramStatus = input<VramStatusResponse | null | undefined>(undefined);
  readonly instances = input<readonly InstanceState[] | undefined>(undefined);
  readonly settings = input<AppSettings | null | undefined>(undefined);

  protected readonly resolvedVramStatus = computed<VramStatusResponse | null>(() => {
    const direct = this.vramStatus();
    return direct !== undefined ? direct : (this.store?.vramStatus() ?? null);
  });

  protected readonly resolvedInstances = computed<readonly InstanceState[]>(() => {
    const direct = this.instances();
    return direct !== undefined ? direct : (this.store?.instances() ?? []);
  });

  protected readonly resolvedSettings = computed<AppSettings | null>(() => {
    const direct = this.settings();
    return direct !== undefined ? direct : (this.store?.settings() ?? null);
  });

  protected readonly vram = computed(() => this.resolvedVramStatus()?.vram ?? null);
  protected readonly hostStats = computed(() => this.resolvedVramStatus()?.host_stats ?? null);

  protected readonly usedGb = computed(() => this.formatGb(this.vram()?.used_bytes ?? 0));
  protected readonly freeGb = computed(() => this.formatGb(this.vram()?.free_bytes ?? 0));
  protected readonly totalGb = computed(() => this.formatGb(this.vram()?.total_bytes ?? 0));

  protected readonly ramUsedGb = computed(() =>
    this.formatGb(this.hostStats()?.sys_ram_used_bytes ?? 0),
  );
  protected readonly ramTotalGb = computed(() =>
    this.formatGb(this.hostStats()?.sys_ram_total_bytes ?? 0),
  );

  protected readonly reserveGb = computed(() => {
    const res = this.resolvedSettings()?.vram_context_reserve_bytes ?? DEFAULT_RESERVE_BYTES;
    return this.formatGb(res);
  });

  protected readonly isLowHeadroom = computed(() => {
    const gpu = this.vram();
    const reserve = this.resolvedSettings()?.vram_context_reserve_bytes ?? DEFAULT_RESERVE_BYTES;
    return gpu ? gpu.free_bytes < reserve : false;
  });

  protected readonly vramSegments = computed<MetricBarSegment[]>(() => {
    const gpu = this.vram();
    if (!gpu || gpu.total_bytes <= 0) {
      return [];
    }

    const activeMemory = (this.resolvedVramStatus()?.instance_memory ?? []).filter(
      (item) => item.vram_bytes > 0,
    );
    const instancesTotal = activeMemory.reduce((acc, item) => acc + item.vram_bytes, 0);
    const systemBytes = Math.max(0, gpu.used_bytes - instancesTotal);

    return [
      {
        label: 'Sistema',
        ratio: systemBytes / gpu.total_bytes,
        colorToken: '--lsm-ink-muted',
      },
      ...activeMemory.map((item, index) => ({
        label: this.segmentLabel(item),
        ratio: item.vram_bytes / gpu.total_bytes,
        colorToken: VRAM_SEGMENT_TOKENS[index % VRAM_SEGMENT_TOKENS.length],
      })),
    ];
  });

  protected readonly ramSegments = computed<MetricBarSegment[]>(() => {
    const host = this.hostStats();
    if (!host || host.sys_ram_total_bytes <= 0) {
      return [];
    }

    const activeMemory = (this.resolvedVramStatus()?.instance_memory ?? []).filter(
      (item) => item.ram_bytes > 0,
    );
    const instancesTotal = activeMemory.reduce((acc, item) => acc + item.ram_bytes, 0);
    const systemBytes = Math.max(0, host.sys_ram_used_bytes - instancesTotal);

    return [
      {
        label: 'Sistema',
        ratio: systemBytes / host.sys_ram_total_bytes,
        colorToken: '--lsm-ink-muted',
      },
      ...activeMemory.map((item, index) => ({
        label: this.segmentLabel(item),
        ratio: item.ram_bytes / host.sys_ram_total_bytes,
        colorToken: RAM_SEGMENT_TOKENS[index % RAM_SEGMENT_TOKENS.length],
      })),
    ];
  });

  protected readonly activePortChips = computed<ActivePortChip[]>(() => {
    const busy = this.resolvedInstances().filter((inst) =>
      ['active', 'starting', 'restarting', 'stopping'].includes(inst.status),
    );
    if (busy.length > 0) {
      return busy.map((inst) => ({
        profileId: inst.profile_id,
        profileName: inst.profile_name,
        port: inst.port,
        pid: inst.pid,
        status: inst.status,
        modeLabel: formatModeLabel(inst.processing_mode),
      }));
    }

    const mem = this.resolvedVramStatus()?.instance_memory ?? [];
    return mem.map((item) => ({
      profileId: item.profile_id,
      profileName: item.profile_name,
      port: item.port,
      pid: item.pid,
      status: 'active' as const,
      modeLabel: null,
    }));
  });

  protected tempChipClasses(tempC: number): string {
    if (tempC >= 80) {
      return 'bg-[var(--lsm-status-warn-bg)] text-[var(--lsm-status-warn)] border-[var(--lsm-status-warn-border)]';
    }
    return 'bg-[var(--lsm-surface-subtle)] text-[var(--lsm-ink-tertiary)] border-[var(--lsm-border-chip)]';
  }

  protected portChipClasses(status: InstanceStatus): string {
    switch (status) {
      case 'active':
        return (
          'bg-[color-mix(in_srgb,var(--lsm-status-active)_8%,var(--lsm-surface))] ' +
          'text-[var(--lsm-status-active)] ' +
          'border-[color-mix(in_srgb,var(--lsm-status-active)_25%,var(--lsm-surface))]'
        );
      case 'restarting':
        return 'bg-[var(--lsm-status-warn-bg)] text-[var(--lsm-status-warn)] border-[var(--lsm-status-warn-border)]';
      case 'starting':
        return 'bg-[var(--lsm-surface-subtle)] text-[var(--lsm-primary)] border-[var(--lsm-border-control)]';
      default:
        return 'bg-[var(--lsm-surface-subtle)] text-[var(--lsm-ink-tertiary)] border-[var(--lsm-border-chip)]';
    }
  }

  protected portDotClass(status: InstanceStatus): string {
    switch (status) {
      case 'active':
        return 'bg-[var(--lsm-status-active)]';
      case 'starting':
        return 'bg-[var(--lsm-primary)]';
      default:
        return 'bg-[var(--lsm-status-stopping)]';
    }
  }

  protected formatGb(bytes: number): string {
    return (bytes / GIB).toFixed(1);
  }

  private segmentLabel(item: InstanceMemoryUsage): string {
    return `${item.profile_name} (:${item.port})`;
  }
}
