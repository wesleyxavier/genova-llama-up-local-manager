import { Component, computed, inject } from '@angular/core';
import { InstancesStore } from '../services/instances.store';

@Component({
  selector: 'app-gpu-status-bar',
  standalone: true,
  template: `
    <section
      class="rounded-xl bg-[#131b2e] border border-white/10 p-4 flex flex-col gap-3"
      data-testid="gpu-status-bar"
    >
      <div class="grid grid-cols-1 lg:grid-cols-12 gap-4 items-center">
        <!-- GPU Info -->
        <div class="lg:col-span-5 flex flex-col gap-1">
          @if (vram(); as gpu) {
            <div class="flex flex-wrap items-center gap-2">
              <span class="text-sm font-semibold text-[#dae2fd]">{{ gpu.gpu_name }}</span>
              @if (gpu.driver_version) {
                <span class="font-mono-tabular text-[10px] px-1.5 py-0.5 rounded bg-[#30c88f]/20 text-[#56e5a9]">
                  DRIVER {{ gpu.driver_version }}
                </span>
              }
              @if (gpu.gpu_temperature_c !== null) {
                <span class="font-mono-tabular text-[10px] px-1.5 py-0.5 rounded bg-[#222a3d] text-[#8ed5ff]">
                  {{ gpu.gpu_temperature_c }}°C
                </span>
              }
            </div>
            <p class="text-xs text-[#bdc8d1]">
              VRAM Livre Real:
              <span class="font-mono-tabular text-[#56e5a9] font-semibold">{{ freeGb() }} GB</span>
              • Reserva mínima obrigatória de contexto:
              <span class="font-mono-tabular text-[#8ed5ff]">{{ reserveGb() }} GB</span>
            </p>
          } @else {
            <div class="flex items-center gap-2">
              <span class="text-sm font-semibold text-[#ffb4ab]">Leitura de VRAM indisponível</span>
              <span class="font-mono-tabular text-[10px] px-1.5 py-0.5 rounded bg-[#93000a] text-[#ffdad6]">
                PERFIS GPU BLOQUEADOS
              </span>
            </div>
            <p class="text-xs text-[#bdc8d1]">
              {{ store.vramStatus()?.vram_error ?? 'GPU NVIDIA não detectada. Perfis Somente CPU permanecem disponíveis.' }}
            </p>
          }
        </div>

        <!-- VRAM + System RAM Bars -->
        <div class="lg:col-span-7 flex flex-col gap-2.5">
          @if (vram(); as gpu) {
            <div class="flex flex-col gap-1">
              <div class="flex justify-between font-mono-tabular text-[11px]">
                <span class="text-[#bdc8d1]">VRAM USADA (SO/Monitores + Instâncias)</span>
                <span class="text-[#dae2fd]">{{ usedGb() }} / {{ totalGb() }} GB ({{ usedPct() }}%)</span>
              </div>
              <div class="w-full h-2 bg-[#222a3d] rounded-full overflow-hidden">
                <div
                  class="h-full rounded-full transition-all duration-300"
                  [class]="isLowHeadroom() ? 'bg-[#f59e0b]' : 'bg-[#56e5a9]'"
                  [style.width.%]="usedPct()"
                ></div>
              </div>
            </div>
          }

          @if (hostStats(); as host) {
            <div class="flex flex-wrap items-center justify-between gap-2 font-mono-tabular text-[11px] text-[#bdc8d1]">
              <span>
                SYS RAM: {{ formatGb(host.sys_ram_used_bytes) }} / {{ formatGb(host.sys_ram_total_bytes) }} GB
                • CPU: {{ host.cpu_logical_cores }} threads lógicas
              </span>
              <span class="px-2 py-0.5 rounded bg-[#171f33] border border-[#56e5a9]/25 text-[#56e5a9] text-[10px]">
                LOOPBACK LOCK • 127.0.0.1 PADRÃO
              </span>
            </div>
          }
        </div>
      </div>

      <!-- PORT POOL -->
      <div class="pt-2 border-t border-white/10 flex flex-wrap items-center justify-between gap-2">
        <div class="flex flex-wrap items-center gap-1.5">
          <span class="font-mono-tabular text-[10px] text-[#87929a] uppercase tracking-wider mr-1">
            Port Pool:
          </span>
          @for (inst of store.instances(); track inst.profile_id) {
            <span
              class="font-mono-tabular text-[10px] px-2 py-0.5 rounded border"
              [class]="
                inst.status === 'active'
                  ? 'bg-[#30c88f]/15 text-[#56e5a9] border-[#56e5a9]/30'
                  : inst.status === 'error'
                    ? 'bg-[#93000a]/50 text-[#ffb4ab] border-[#ffb4ab]/30'
                    : inst.status === 'starting' || inst.status === 'restarting'
                      ? 'bg-[#f59e0b]/15 text-[#f59e0b] border-[#f59e0b]/30'
                      : 'bg-[#171f33] text-[#87929a] border-white/10'
              "
            >
              :{{ inst.port }} [{{ inst.profile_name }} • {{ inst.processing_mode === 'cpu_only' ? 'CPU' : 'GPU' }}
              @if (inst.pid) {
                • PID {{ inst.pid }}
              }
              ]
            </span>
          }
        </div>
        <span class="font-mono-tabular text-[10px] text-[#56e5a9]">
          Execução direta sem scripts externos
        </span>
      </div>
    </section>
  `,
})
export class GpuStatusBarComponent {
  readonly store = inject(InstancesStore);

  readonly vram = computed(() => this.store.vramStatus()?.vram ?? null);
  readonly hostStats = computed(() => this.store.vramStatus()?.host_stats ?? null);

  readonly usedGb = computed(() => this.formatGb(this.vram()?.used_bytes ?? 0));
  readonly freeGb = computed(() => this.formatGb(this.vram()?.free_bytes ?? 0));
  readonly totalGb = computed(() => this.formatGb(this.vram()?.total_bytes ?? 0));

  readonly reserveGb = computed(() => {
    const res = this.store.settings()?.vram_context_reserve_bytes ?? 2 * 1024 ** 3;
    return this.formatGb(res);
  });

  readonly usedPct = computed(() => {
    const gpu = this.vram();
    if (!gpu || gpu.total_bytes === 0) return 0;
    return Math.min(100, Math.round((gpu.used_bytes / gpu.total_bytes) * 100));
  });

  readonly isLowHeadroom = computed(() => {
    const gpu = this.vram();
    const reserve = this.store.settings()?.vram_context_reserve_bytes ?? 2 * 1024 ** 3;
    return gpu ? gpu.free_bytes < reserve : false;
  });

  formatGb(bytes: number): string {
    return (bytes / 1024 ** 3).toFixed(1);
  }
}
