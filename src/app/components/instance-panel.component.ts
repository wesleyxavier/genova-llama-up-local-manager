import { Component, computed, inject, signal } from '@angular/core';
import { InstancesStore } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import { UptimeClockService } from '../services/uptime-clock.service';
import { HealthCheckResult, InstanceState, Profile } from '../types/ipc';
import { AlertBannerComponent } from './alert-banner.component';
import { GpuStatusBarComponent } from './gpu-status-bar.component';

@Component({
  selector: 'app-instance-panel',
  standalone: true,
  imports: [AlertBannerComponent, GpuStatusBarComponent],
  template: `
    <div class="flex flex-col gap-5">
      <!-- Header -->
      <div class="flex flex-col md:flex-row md:items-center justify-between gap-3">
        <div class="flex flex-col gap-1">
          <div class="flex flex-wrap items-center gap-2.5">
            <h1 class="text-2xl font-semibold text-[#dae2fd] tracking-tight">
              Instâncias do llama-server
            </h1>
            <span
              class="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-[#222a3d] font-mono-tabular text-[11px] text-[#bdc8d1]"
            >
              <span class="w-2 h-2 rounded-full bg-[#56e5a9]"></span>
              {{ store.activeInstancesCount() }} Ativa(s) • {{ stoppedCount() }} Parada(s)
            </span>
          </div>
          <p class="text-xs text-[#bdc8d1]">
            Controle multi-instância, guarda de VRAM (reserva mínima de 2 GB), recuperação 5x e telemetria local.
          </p>
        </div>

        <div class="flex items-center gap-2">
          <button
            type="button"
            (click)="store.reloadAll()"
            class="px-3 py-2 rounded-lg bg-[#171f33] hover:bg-[#222a3d] border border-white/10 text-xs text-[#bdc8d1] hover:text-[#dae2fd] cursor-pointer"
          >
            ↻ Atualizar
          </button>
          <button
            type="button"
            data-testid="btn-open-profiles"
            (click)="store.activeTab.set('profiles')"
            class="px-3.5 py-2 rounded-lg bg-[#38bdf8] hover:bg-[#7bd0ff] text-[#00354a] text-xs font-semibold cursor-pointer"
          >
            + Configurar / Novo Perfil
          </button>
        </div>
      </div>

      <!-- Critical Alerts -->
      @if (store.unacknowledgedAlerts().length > 0) {
        <app-alert-banner [alerts]="store.unacknowledgedAlerts()" />
      }

      <!-- Action Error Banner (e.g. VRAM block, port in use, missing file) -->
      @if (store.actionError(); as err) {
        <div
          data-testid="action-error-banner"
          class="rounded-xl bg-[#93000a]/30 border border-[#ffb4ab]/40 p-3.5 flex flex-col md:flex-row md:items-center justify-between gap-3"
        >
          <div class="flex flex-col gap-1">
            <div class="flex items-center gap-2">
              <span class="font-mono-tabular text-[10px] px-1.5 py-0.5 rounded bg-[#93000a] text-[#ffdad6] font-semibold">
                {{ err.code }}
              </span>
              <span class="text-sm font-semibold text-[#ffb4ab]">Ativação bloqueada</span>
            </div>
            <p class="text-xs text-[#dae2fd]">{{ err.message }}</p>
          </div>
          <button
            type="button"
            (click)="store.actionError.set(null)"
            class="px-2.5 py-1 rounded bg-[#222a3d] text-xs text-[#dae2fd] hover:bg-[#31394d] self-end md:self-auto cursor-pointer"
          >
            Fechar
          </button>
        </div>
      }

      <!-- Instance Cards Grid -->
      <div class="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
        @for (inst of store.instances(); track inst.profile_id) {
          @let prof = profileFor(inst.profile_id);
          <article
            [attr.data-testid]="'instance-card-' + inst.profile_id"
            class="relative flex flex-col rounded-xl bg-[#131b2e] border transition-colors overflow-hidden shadow-lg"
            [class]="cardBorderClass(inst.status)"
          >
            <!-- Top status accent bar -->
            <div class="h-1 w-full" [class]="topAccentClass(inst.status)"></div>

            <div class="p-4 flex flex-col gap-3 flex-1 justify-between">
              <div class="flex flex-col gap-3">
                <!-- Header -->
                <div class="flex items-start justify-between gap-2">
                  <div class="min-w-0">
                    <div class="flex flex-wrap items-center gap-1.5 font-mono-tabular text-[10px] text-[#87929a]">
                      <span>{{ inst.pid ? 'PID ' + inst.pid : 'OFFLINE' }}</span>
                      <span>•</span>
                      <span>PORTA :{{ inst.port }}</span>
                      @if (inst.processing_mode === 'cpu_only') {
                        <span class="px-1.5 py-0.5 rounded bg-[#3131c0]/50 text-[#c0c1ff]">
                          SOMENTE CPU
                        </span>
                      } @else {
                        <span class="px-1.5 py-0.5 rounded bg-[#222a3d] text-[#8ed5ff]">
                          GPU TOTAL
                        </span>
                      }
                      @if (inst.reattached) {
                        <span class="px-1.5 py-0.5 rounded bg-[#f59e0b]/20 text-[#f59e0b]">
                          REASSUMIDA
                        </span>
                      }
                    </div>
                    <h2 class="text-base font-semibold text-[#dae2fd] truncate mt-0.5">
                      {{ inst.profile_name }}
                    </h2>
                  </div>

                  <span
                    [attr.data-testid]="'instance-status-' + inst.profile_id"
                    class="shrink-0 font-mono-tabular text-[10px] px-2.5 py-1 rounded-full font-semibold uppercase tracking-wide"
                    [class]="statusBadgeClass(inst.status)"
                  >
                    {{ statusLabel(inst) }}
                  </span>
                </div>

                <!-- Micro-telemetry Matrix -->
                <div class="grid grid-cols-3 gap-2 p-2.5 rounded-lg bg-[#060e20]/70 border border-white/5">
                  <div class="flex flex-col">
                    <span class="font-mono-tabular text-[9px] text-[#87929a] uppercase">Saúde /health</span>
                    <span class="font-mono-tabular text-xs font-semibold mt-0.5" [class]="healthTextClass(inst)">
                      {{ healthLabel(inst) }}
                    </span>
                  </div>
                  <div class="flex flex-col">
                    <span class="font-mono-tabular text-[9px] text-[#87929a] uppercase">Tempo Ativo</span>
                    <span
                      [attr.data-testid]="'instance-uptime-' + inst.profile_id"
                      class="font-mono-tabular text-xs font-semibold text-[#dae2fd] mt-0.5"
                    >
                      {{ clock.formatUptime(inst.activated_at_epoch_ms) }}
                    </span>
                  </div>
                  <div class="flex flex-col">
                    <span class="font-mono-tabular text-[9px] text-[#87929a] uppercase">Velocidade</span>
                    <span class="font-mono-tabular text-xs font-semibold text-[#8ed5ff] mt-0.5">
                      {{
                        inst.telemetry
                          ? inst.telemetry.tokens_per_sec.toFixed(1) + ' t/s'
                          : '—'
                      }}
                    </span>
                  </div>
                </div>

                <!-- Activation Date/Time (FR-020) + Slots / TTFT -->
                <div class="flex flex-wrap items-center justify-between gap-2 text-[11px] font-mono-tabular text-[#bdc8d1]">
                  <span>
                    @if (inst.activated_at_utc) {
                      Ativado: {{ formatDateTime(inst.activated_at_utc) }}
                    } @else {
                      Ativado: —
                    }
                  </span>
                  @if (inst.telemetry) {
                    <span class="text-[#87929a]">
                      Slots: {{ inst.telemetry.slots_active }}/{{ inst.telemetry.slots_total }}
                      @if (inst.telemetry.ttft_ms !== null) {
                        • TTFT {{ inst.telemetry.ttft_ms.toFixed(0) }}ms
                      }
                    </span>
                  }
                </div>

                <!-- Model path & endpoint -->
                @if (prof) {
                  <div class="flex flex-col gap-1.5">
                    <div class="flex items-center justify-between text-[10px] font-mono-tabular text-[#87929a]">
                      <span>MODELO (.GGUF) • -c {{ prof.context_size }}</span>
                      <span>{{ inst.model_size_bytes ? formatGb(inst.model_size_bytes) + ' GB' : '' }}</span>
                    </div>
                    <div
                      class="px-2.5 py-1.5 rounded bg-[#222a3d]/70 font-mono-tabular text-[11px] text-[#dae2fd] truncate"
                      [title]="prof.model_path || 'Nenhum modelo selecionado'"
                    >
                      {{ fileNameOnly(prof.model_path) || 'Nenhum modelo .gguf configurado' }}
                    </div>

                    <div class="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-[#171f33] border border-white/5">
                      <span class="font-mono-tabular text-[11px] text-[#8ed5ff] truncate">
                        http://{{ prof.host }}:{{ prof.port }}
                      </span>
                      <div class="flex items-center gap-1 shrink-0">
                        <button
                          type="button"
                          (click)="copyUrl(prof.host, prof.port)"
                          class="px-1.5 py-0.5 rounded bg-[#222a3d] hover:bg-[#31394d] text-[10px] font-mono-tabular text-[#bdc8d1] cursor-pointer"
                        >
                          COPIAR
                        </button>
                        <button
                          type="button"
                          (click)="runHealthTest(inst.profile_id)"
                          class="px-1.5 py-0.5 rounded bg-[#222a3d] hover:bg-[#38bdf8] hover:text-[#00354a] text-[10px] font-mono-tabular text-[#dae2fd] cursor-pointer"
                        >
                          TEST
                        </button>
                      </div>
                    </div>

                    @if (healthProbeById()[inst.profile_id]; as hc) {
                      <div class="font-mono-tabular text-[10px] text-[#8ed5ff]">
                        Teste /health: {{ hc.healthy ? '200 OK' : 'Falha' }} ({{ hc.raw_status }} • {{ hc.latency_ms }}ms)
                      </div>
                    }
                  </div>
                }

                <!-- Auto-Restart Recovery Panel (US3) -->
                @if (inst.status === 'restarting') {
                  <div class="p-2.5 rounded-lg bg-[#f59e0b]/10 border border-[#f59e0b]/30 flex flex-col gap-2">
                    <div class="flex items-center justify-between text-xs">
                      <span class="font-semibold text-[#f59e0b]">
                        Reiniciando automaticamente (tentativa {{ inst.restart_attempt }} de {{ inst.max_restart_attempts }})
                      </span>
                      @if (inst.last_exit_code !== null) {
                        <span class="font-mono-tabular text-[10px] text-[#bdc8d1]">
                          exit={{ inst.last_exit_code }}
                        </span>
                      }
                    </div>
                    <div class="flex flex-wrap gap-1.5">
                      <button
                        type="button"
                        (click)="skipBackoff(inst.profile_id)"
                        class="px-2 py-1 rounded bg-[#38bdf8] text-[#00354a] text-[11px] font-semibold cursor-pointer"
                      >
                        Pular Backoff
                      </button>
                      <button
                        type="button"
                        (click)="togglePause(inst)"
                        class="px-2 py-1 rounded bg-[#222a3d] text-[#dae2fd] text-[11px] cursor-pointer"
                      >
                        {{ inst.auto_restart_paused ? 'Retomar Auto-Restart' : 'Pausar Auto-Restart' }}
                      </button>
                    </div>
                  </div>
                }

                <!-- Permanent Error Panel (5/5 exhausted or startup error) -->
                @if (inst.status === 'error') {
                  <div class="p-2.5 rounded-lg bg-[#93000a]/25 border border-[#ffb4ab]/30 flex flex-col gap-2">
                    <div class="flex items-center justify-between text-xs">
                      <span class="font-semibold text-[#ffb4ab]">
                        {{
                          inst.restart_attempt >= inst.max_restart_attempts
                            ? 'Falha permanente (5/5 tentativas)'
                            : 'Erro na instância'
                        }}
                      </span>
                      @if (inst.last_exit_code !== null) {
                        <span class="font-mono-tabular text-[10px] text-[#ffb4ab]">
                          exit={{ inst.last_exit_code }}
                        </span>
                      }
                    </div>
                    @if (inst.last_error) {
                      <p class="text-[11px] text-[#ffdad6]">{{ inst.last_error }}</p>
                    }
                    <div class="flex flex-wrap gap-1.5">
                      <button
                        type="button"
                        (click)="clearError(inst.profile_id, true)"
                        class="px-2 py-1 rounded bg-[#38bdf8] text-[#00354a] text-[11px] font-semibold cursor-pointer"
                      >
                        Resetar e Tentar Novamente
                      </button>
                      <button
                        type="button"
                        (click)="clearError(inst.profile_id, false)"
                        class="px-2 py-1 rounded bg-[#222a3d] text-[#dae2fd] text-[11px] cursor-pointer"
                      >
                        Limpar Falha
                      </button>
                    </div>
                  </div>
                }
              </div>

              <!-- Card Footer Actions -->
              <div class="pt-2 border-t border-white/10 flex flex-wrap items-center gap-2">
                @if (inst.status === 'stopped' || inst.status === 'error') {
                  <button
                    type="button"
                    [attr.data-testid]="'btn-start-' + inst.profile_id"
                    (click)="store.startInstance(inst.profile_id)"
                    class="flex-1 px-3 py-1.5 rounded-lg bg-[#38bdf8] hover:bg-[#7bd0ff] text-[#00354a] text-xs font-semibold cursor-pointer"
                  >
                    ▶ Ativar
                  </button>
                } @else {
                  <button
                    type="button"
                    [attr.data-testid]="'btn-stop-' + inst.profile_id"
                    (click)="store.stopInstance(inst.profile_id)"
                    [disabled]="inst.status === 'stopping'"
                    class="flex-1 px-3 py-1.5 rounded-lg bg-[#93000a]/60 hover:bg-[#93000a] text-[#ffdad6] text-xs font-semibold disabled:opacity-50 cursor-pointer"
                  >
                    ■ Parar
                  </button>
                  <button
                    type="button"
                    (click)="store.restartInstance(inst.profile_id)"
                    class="px-2.5 py-1.5 rounded-lg bg-[#222a3d] hover:bg-[#31394d] text-[#dae2fd] text-xs cursor-pointer"
                  >
                    ↻ Reiniciar
                  </button>
                }

                <button
                  type="button"
                  [attr.data-testid]="'btn-shell-' + inst.profile_id"
                  (click)="store.openShellFor(inst.profile_id)"
                  class="px-2.5 py-1.5 rounded-lg bg-[#222a3d] hover:bg-[#31394d] text-[#8ed5ff] text-xs font-medium cursor-pointer"
                >
                  Shell
                </button>
                <button
                  type="button"
                  (click)="store.openProfileEditor(inst.profile_id)"
                  class="px-2.5 py-1.5 rounded-lg bg-[#171f33] hover:bg-[#222a3d] border border-white/10 text-[#bdc8d1] text-xs cursor-pointer"
                >
                  Editar
                </button>
              </div>
            </div>
          </article>
        }
      </div>

      <!-- Bottom GPU / System RAM / Port Pool Bar -->
      <app-gpu-status-bar />
    </div>
  `,
})
export class InstancePanelComponent {
  readonly store = inject(InstancesStore);
  readonly clock = inject(UptimeClockService);
  private readonly api = inject(TauriClientService);

  readonly healthProbeById = signal<Record<string, HealthCheckResult>>({});

  readonly stoppedCount = computed(
    () =>
      this.store.instances().filter((i) => i.status === 'stopped' || i.status === 'error')
        .length,
  );

  profileFor(profileId: string): Profile | undefined {
    return this.store.profiles().find((p) => p.id === profileId);
  }

  fileNameOnly(path: string): string {
    if (!path) return '';
    const parts = path.split(/[\\/]/);
    return parts[parts.length - 1] || path;
  }

  formatGb(bytes: number): string {
    return (bytes / 1024 ** 3).toFixed(2);
  }

  formatDateTime(iso: string): string {
    const d = new Date(iso);
    return Number.isNaN(d.getTime()) ? iso : d.toLocaleString('pt-BR');
  }

  statusLabel(inst: InstanceState): string {
    switch (inst.status) {
      case 'active':
        return inst.processing_mode === 'cpu_only' ? 'Ativo (CPU)' : 'Ativo';
      case 'starting':
        return 'Iniciando';
      case 'restarting':
        return `Reiniciando (${inst.restart_attempt}/${inst.max_restart_attempts})`;
      case 'stopping':
        return 'Encerrando';
      case 'error':
        return 'Erro';
      default:
        return 'Parado';
    }
  }

  statusBadgeClass(status: InstanceState['status']): string {
    switch (status) {
      case 'active':
        return 'bg-[#30c88f]/25 text-[#56e5a9] border border-[#56e5a9]/30';
      case 'starting':
      case 'restarting':
      case 'stopping':
        return 'bg-[#f59e0b]/20 text-[#f59e0b] border border-[#f59e0b]/30';
      case 'error':
        return 'bg-[#93000a]/80 text-[#ffb4ab] border border-[#ffb4ab]/30';
      default:
        return 'bg-[#222a3d] text-[#87929a] border border-white/10';
    }
  }

  cardBorderClass(status: InstanceState['status']): string {
    switch (status) {
      case 'active':
        return 'border-[#56e5a9]/30';
      case 'error':
        return 'border-[#ffb4ab]/35';
      case 'restarting':
      case 'starting':
        return 'border-[#f59e0b]/35';
      default:
        return 'border-white/10';
    }
  }

  topAccentClass(status: InstanceState['status']): string {
    switch (status) {
      case 'active':
        return 'bg-[#56e5a9]';
      case 'error':
        return 'bg-[#ef4444]';
      case 'restarting':
      case 'starting':
      case 'stopping':
        return 'bg-[#f59e0b]';
      default:
        return 'bg-[#3e484f]';
    }
  }

  healthLabel(inst: InstanceState): string {
    if (inst.status === 'active') return '200 OK';
    if (inst.status === 'starting' || inst.status === 'restarting') return '503 Loading';
    if (inst.status === 'error') return 'ERR';
    return 'Offline';
  }

  healthTextClass(inst: InstanceState): string {
    if (inst.status === 'active') return 'text-[#56e5a9]';
    if (inst.status === 'starting' || inst.status === 'restarting') return 'text-[#f59e0b]';
    if (inst.status === 'error') return 'text-[#ffb4ab]';
    return 'text-[#87929a]';
  }

  async copyUrl(host: string, port: number): Promise<void> {
    const url = `http://${host}:${port}`;
    await navigator.clipboard.writeText(url);
    this.store.showToast(`URL copiada: ${url}`);
  }

  async runHealthTest(profileId: string): Promise<void> {
    try {
      const res = await this.api.testInstanceHealth(profileId);
      this.healthProbeById.update((m) => ({ ...m, [profileId]: res }));
    } catch (err) {
      this.store.handleError(err);
    }
  }

  async skipBackoff(profileId: string): Promise<void> {
    try {
      await this.api.skipRestartBackoff(profileId);
    } catch (err) {
      this.store.handleError(err);
    }
  }

  async togglePause(inst: InstanceState): Promise<void> {
    try {
      await this.api.toggleAutoRestartPause(inst.profile_id, !inst.auto_restart_paused);
    } catch (err) {
      this.store.handleError(err);
    }
  }

  async clearError(profileId: string, retryNow: boolean): Promise<void> {
    try {
      await this.api.clearInstanceError(profileId, retryNow);
    } catch (err) {
      this.store.handleError(err);
    }
  }
}
