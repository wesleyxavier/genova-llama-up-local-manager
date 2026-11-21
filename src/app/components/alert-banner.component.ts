import { Component, inject, input } from '@angular/core';
import { InstancesStore } from '../services/instances.store';
import { AppAlert } from '../types/ipc';

@Component({
  selector: 'app-alert-banner',
  standalone: true,
  template: `
    @for (alert of alerts(); track alert.id) {
      <div
        data-testid="alert-banner"
        class="relative overflow-hidden rounded-xl bg-[#171f33] border border-[#ffb4ab]/30 p-3.5 flex flex-col lg:flex-row lg:items-center justify-between gap-3 shadow-lg"
      >
        <div
          class="absolute left-0 top-0 bottom-0 w-1.5"
          [class]="alert.kind === 'context_limit_exceeded' ? 'bg-[#ef4444]' : 'bg-[#f59e0b]'"
        ></div>

        <div class="flex items-start gap-3 pl-2">
          <div
            class="w-8 h-8 rounded-lg bg-[#93000a]/80 text-[#ffb4ab] flex items-center justify-center shrink-0 font-bold"
          >
            !
          </div>
          <div class="flex flex-col gap-0.5">
            <div class="flex flex-wrap items-center gap-2">
              <span
                class="font-mono-tabular text-[10px] uppercase px-1.5 py-0.5 rounded bg-[#93000a] text-[#ffdad6] font-semibold"
              >
                {{
                  alert.kind === 'context_limit_exceeded'
                    ? 'Alerta Prioritário: Estouro de Contexto'
                    : alert.kind === 'restart_exhausted'
                      ? 'Falha Permanente (5/5)'
                      : 'Alerta de Execução'
                }}
              </span>
              <span class="font-mono-tabular text-[10px] text-[#87929a]">
                {{ alert.profile_name }} • PORTA {{ alert.port }} • {{ formatTime(alert.timestamp_utc) }}
              </span>
            </div>
            <p class="text-[13px] text-[#dae2fd] mt-0.5">{{ alert.message }}</p>
            @if (alert.guidance) {
              <p class="text-[12px] text-[#8ed5ff]">{{ alert.guidance }}</p>
            }
          </div>
        </div>

        <div class="flex flex-wrap items-center gap-2 shrink-0 pl-2 lg:pl-0">
          @if (alert.kind === 'context_limit_exceeded' && alert.suggested_context_size) {
            <button
              type="button"
              data-testid="alert-increase-ctx"
              (click)="store.increaseContextAndRestart(alert.profile_id, alert.suggested_context_size!)"
              class="px-3 py-1.5 rounded-lg bg-[#38bdf8] text-[#00354a] hover:bg-[#7bd0ff] text-xs font-semibold cursor-pointer"
            >
              Aumentar (-c {{ alert.suggested_context_size }}) e Reiniciar
            </button>
            <button
              type="button"
              (click)="store.eraseKvCache(alert.profile_id)"
              class="px-2.5 py-1.5 rounded-lg bg-[#222a3d] text-[#dae2fd] hover:bg-[#31394d] text-xs cursor-pointer"
            >
              Limpar KV Cache
            </button>
          }
          <button
            type="button"
            (click)="store.openShellFor(alert.profile_id)"
            class="px-2.5 py-1.5 rounded-lg bg-[#222a3d] text-[#dae2fd] hover:bg-[#31394d] text-xs font-medium cursor-pointer"
          >
            Ver Shell
          </button>
          <button
            type="button"
            (click)="store.openProfileEditor(alert.profile_id)"
            class="px-2.5 py-1.5 rounded-lg bg-[#222a3d] text-[#bdc8d1] hover:bg-[#31394d] text-xs cursor-pointer"
          >
            Ajustar Perfil
          </button>
          <button
            type="button"
            (click)="store.acknowledgeAlert(alert.id)"
            class="px-2 py-1.5 rounded-lg text-[#87929a] hover:text-[#dae2fd] text-xs cursor-pointer"
            title="Dispensar alerta"
          >
            ✕
          </button>
        </div>
      </div>
    }
  `,
})
export class AlertBannerComponent {
  readonly store = inject(InstancesStore);
  readonly alerts = input.required<AppAlert[]>();

  formatTime(iso: string): string {
    const d = new Date(iso);
    return Number.isNaN(d.getTime()) ? iso : d.toLocaleTimeString('pt-BR');
  }
}
