import { CdkTrapFocus } from '@angular/cdk/a11y';
import { ChangeDetectionStrategy, Component, computed, inject } from '@angular/core';
import { InstancesStore } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import { ProcessingMode } from '../types/ipc';
import { ActionButtonComponent } from '../ui/action-button.component';
import { IconComponent } from '../ui/icon.component';

const MODE_LABELS: Record<ProcessingMode, string> = {
  gpu: 'GPU',
  cpu_only: 'Somente CPU',
  hybrid: 'Híbrido MoE',
};

/**
 * Modal de confirmação ao fechar a janela principal com instâncias em execução.
 */
@Component({
  selector: 'app-close-confirm-modal',
  standalone: true,
  imports: [CdkTrapFocus, ActionButtonComponent, IconComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.closeConfirmOpen()) {
      <div
        data-testid="close-confirm-modal"
        class="fixed inset-0 z-50 bg-[color-mix(in_srgb,var(--lsm-ink-primary)_32%,transparent)] backdrop-blur-xs flex items-center justify-center p-4"
        (click)="onBackdropClick($event)"
      >
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="close-confirm-modal-title"
          aria-describedby="close-confirm-modal-desc"
          tabindex="-1"
          cdkTrapFocus
          [cdkTrapFocusAutoCapture]="true"
          (keydown.escape)="cancel()"
          class="w-full max-w-lg rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] overflow-hidden"
        >
          <div
            class="p-5 border-b border-[var(--lsm-border-subtle)] flex items-start justify-between gap-3"
          >
            <div class="flex items-start gap-3">
              <div
                class="w-10 h-10 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-status-warn-bg)] text-[var(--lsm-status-warn)] border border-[var(--lsm-status-warn-border)] flex items-center justify-center shrink-0"
              >
                <lsm-icon name="power_settings_new" [size]="20" />
              </div>
              <div class="flex flex-col gap-1">
                <h2
                  id="close-confirm-modal-title"
                  class="m-0 text-base font-semibold text-[var(--lsm-ink-primary)]"
                >
                  Encerrar o Llama Manager?
                </h2>
                <p
                  id="close-confirm-modal-desc"
                  class="m-0 text-xs text-[var(--lsm-ink-secondary)] leading-relaxed"
                >
                  Existem {{ busyInstances().length }} instância(s) ativa(s). Encerrar o aplicativo
                  finalizará toda a árvore de processos sem deixar órfãos.
                </p>
              </div>
            </div>

            <lsm-action-button
              variant="ghost"
              [iconOnly]="true"
              icon="close"
              ariaLabel="Cancelar e manter aplicativo aberto"
              (pressed)="cancel()"
            />
          </div>

          <div class="p-5 flex flex-col gap-2 max-h-60 overflow-y-auto">
            @for (inst of busyInstances(); track inst.profile_id) {
              <div
                class="p-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-bg)] border border-[var(--lsm-border-subtle)] flex items-center justify-between gap-3 text-xs"
              >
                <div class="min-w-0">
                  <div class="font-semibold text-[var(--lsm-ink-primary)] truncate">
                    {{ inst.profile_name }}
                  </div>
                  <div class="font-mono-tabular text-[11px] text-[var(--lsm-ink-secondary)] mt-0.5">
                    Porta {{ inst.port }} • {{ modeLabel(inst.processing_mode) }}
                  </div>
                </div>
                <span
                  class="font-mono-tabular text-xs px-2.5 py-1 rounded-[var(--lsm-radius-chip)] bg-[var(--lsm-surface-subtle)] text-[var(--lsm-ink-tertiary)] border border-[var(--lsm-border-chip)] font-medium shrink-0"
                >
                  PID {{ inst.pid ?? '—' }}
                </span>
              </div>
            }
          </div>

          <div
            class="px-5 py-4 bg-[var(--lsm-bg)] border-t border-[var(--lsm-border-subtle)] flex flex-wrap items-center justify-between gap-2"
          >
            <lsm-action-button variant="ghost" (pressed)="cancel()"> Cancelar </lsm-action-button>

            <div class="flex flex-wrap items-center gap-2">
              <lsm-action-button
                variant="secondary"
                testId="btn-minimize-tray"
                (pressed)="hideOnly()"
              >
                Apenas minimizar para a bandeja
              </lsm-action-button>
              <lsm-action-button variant="danger" testId="btn-shutdown-exit" (pressed)="quitAll()">
                Encerrar tudo e sair
              </lsm-action-button>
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

  protected modeLabel(mode: ProcessingMode): string {
    return MODE_LABELS[mode] ?? mode;
  }

  protected cancel(): void {
    this.store.closeConfirmOpen.set(false);
  }

  protected onBackdropClick(event: MouseEvent): void {
    if (event.target === event.currentTarget) {
      this.cancel();
    }
  }

  async hideOnly(): Promise<void> {
    this.store.closeConfirmOpen.set(false);
    await this.api.hideMainWindow();
  }

  async quitAll(): Promise<void> {
    this.store.closeConfirmOpen.set(false);
    await this.api.shutdownAndQuit();
  }
}
