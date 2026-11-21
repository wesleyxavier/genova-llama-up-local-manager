import { Component, inject } from '@angular/core';
import { InstancesStore } from '../services/instances.store';

@Component({
  selector: 'app-orphan-recovery-modal',
  standalone: true,
  template: `
    @if (store.orphans().length > 0) {
      <div
        data-testid="orphan-recovery-modal"
        class="fixed inset-0 z-50 bg-[#060e20]/85 backdrop-blur-md flex items-center justify-center p-4"
      >
        <div class="w-full max-w-lg rounded-xl bg-[#171f33] border border-[#f59e0b]/40 shadow-2xl overflow-hidden">
          <div class="p-4 bg-[#222a3d]/70">
            <h3 class="text-base font-semibold text-[#f59e0b]">
              Instâncias Remanescentes Detectadas
            </h3>
            <p class="text-xs text-[#bdc8d1] mt-1">
              O aplicativo detectou processos <code class="font-mono-tabular">llama-server</code> iniciados
              anteriormente que ainda estão em execução após um encerramento abrupto. Escolha encerrá-los ou
              reassumir o controle.
            </p>
          </div>

          <div class="p-4 flex flex-col gap-2.5 max-h-64 overflow-y-auto">
            @for (orphan of store.orphans(); track orphan.profile_id) {
              <div class="p-3 rounded-lg bg-[#060e20]/70 border border-white/10 flex flex-col sm:flex-row sm:items-center justify-between gap-2">
                <div>
                  <div class="text-sm font-semibold text-[#dae2fd]">{{ orphan.profile_name }}</div>
                  <div class="font-mono-tabular text-[11px] text-[#87929a]">
                    PID {{ orphan.pid }} • Porta {{ orphan.port }} • /health:
                    <span [class]="orphan.healthy ? 'text-[#56e5a9]' : 'text-[#f59e0b]'">
                      {{ orphan.healthy ? 'OK' : 'Sem resposta' }}
                    </span>
                  </div>
                </div>
                <div class="flex items-center gap-2 shrink-0">
                  <button
                    type="button"
                    (click)="store.resolveOrphan(orphan.profile_id, 'terminate')"
                    class="px-2.5 py-1.5 rounded-lg bg-[#93000a]/70 hover:bg-[#93000a] text-xs text-[#ffdad6] cursor-pointer"
                  >
                    Encerrar
                  </button>
                  <button
                    type="button"
                    (click)="store.resolveOrphan(orphan.profile_id, 'reattach')"
                    class="px-2.5 py-1.5 rounded-lg bg-[#38bdf8] hover:bg-[#7bd0ff] text-xs font-semibold text-[#00354a] cursor-pointer"
                  >
                    Reassumir Controle
                  </button>
                </div>
              </div>
            }
          </div>
        </div>
      </div>
    }
  `,
})
export class OrphanRecoveryModalComponent {
  readonly store = inject(InstancesStore);
}
