import { Component, computed, inject } from '@angular/core';
import { InstancesStore } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';

@Component({
  selector: 'app-close-confirm-modal',
  standalone: true,
  template: `
    @if (store.closeConfirmOpen()) {
      <div
        data-testid="close-confirm-modal"
        class="fixed inset-0 z-50 bg-[#060e20]/80 backdrop-blur-md flex items-center justify-center p-4"
      >
        <div class="w-full max-w-lg rounded-xl bg-[#171f33] border border-white/15 shadow-2xl overflow-hidden">
          <div class="p-4 bg-[#222a3d]/70 flex items-start justify-between gap-3">
            <div>
              <h3 class="text-base font-semibold text-[#dae2fd]">
                Encerrar Llama Server Manager?
              </h3>
              <p class="text-xs text-[#bdc8d1] mt-1">
                Existem {{ busyInstances().length }} instância(s) ativa(s). Encerrar o aplicativo finalizará toda a
                árvore de processos sem deixar órfãos.
              </p>
            </div>
            <button
              type="button"
              (click)="store.closeConfirmOpen.set(false)"
              class="text-[#87929a] hover:text-[#dae2fd] cursor-pointer"
            >
              ✕
            </button>
          </div>

          <div class="p-4 flex flex-col gap-2 max-h-56 overflow-y-auto">
            @for (inst of busyInstances(); track inst.profile_id) {
              <div class="p-2.5 rounded-lg bg-[#060e20]/70 border border-white/10 flex items-center justify-between text-xs">
                <div>
                  <div class="font-semibold text-[#dae2fd]">{{ inst.profile_name }}</div>
                  <div class="font-mono-tabular text-[11px] text-[#87929a]">
                    Porta {{ inst.port }} • {{ inst.processing_mode === 'cpu_only' ? 'Somente CPU' : 'GPU' }}
                  </div>
                </div>
                <span class="font-mono-tabular text-[#8ed5ff] font-semibold">
                  PID {{ inst.pid ?? '—' }}
                </span>
              </div>
            }
          </div>

          <div class="p-4 bg-[#060e20]/80 border-t border-white/10 flex flex-wrap items-center justify-between gap-2">
            <button
              type="button"
              (click)="store.closeConfirmOpen.set(false)"
              class="px-3 py-1.5 rounded-lg bg-[#222a3d] text-xs text-[#dae2fd] cursor-pointer"
            >
              Cancelar
            </button>
            <div class="flex items-center gap-2">
              <button
                type="button"
                (click)="hideOnly()"
                class="px-3 py-1.5 rounded-lg bg-[#222a3d] hover:bg-[#31394d] text-xs text-[#8ed5ff] cursor-pointer"
              >
                Apenas Minimizar p/ Bandeja
              </button>
              <button
                type="button"
                data-testid="btn-confirm-quit-all"
                (click)="quitAll()"
                class="px-3.5 py-1.5 rounded-lg bg-[#ef4444] hover:bg-[#dc2626] text-white text-xs font-semibold cursor-pointer"
              >
                Encerrar Tudo e Sair
              </button>
            </div>
          </div>
        </div>
      </div>
    }
  `,
})
export class CloseConfirmModalComponent {
  readonly store = inject(InstancesStore);
  private readonly api = inject(TauriClientService);

  readonly busyInstances = computed(() =>
    this.store.instances().filter((i) => ['active', 'starting', 'restarting'].includes(i.status)),
  );

  async hideOnly(): Promise<void> {
    this.store.closeConfirmOpen.set(false);
    await this.api.hideMainWindow();
  }

  async quitAll(): Promise<void> {
    this.store.closeConfirmOpen.set(false);
    await this.api.shutdownAndQuit();
  }
}
