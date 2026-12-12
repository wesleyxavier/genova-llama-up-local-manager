import { CdkTrapFocus } from '@angular/cdk/a11y';
import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { InstancesStore } from '../services/instances.store';
import { ActionButtonComponent } from '../ui/action-button.component';
import { IconComponent } from '../ui/icon.component';
import { StatusPillComponent } from '../ui/status-pill.component';

/**
 * Modal de recuperação exibido quando processos `llama-server` remanescentes
 * são detectados na inicialização após encerramento abrupto.
 */
@Component({
  selector: 'app-orphan-recovery-modal',
  standalone: true,
  imports: [CdkTrapFocus, ActionButtonComponent, IconComponent, StatusPillComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.orphans().length > 0) {
      <div
        data-testid="orphan-recovery-modal"
        class="fixed inset-0 z-50 bg-[color-mix(in_srgb,var(--lsm-ink-primary)_32%,transparent)] backdrop-blur-xs flex items-center justify-center p-4"
      >
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="orphan-recovery-modal-title"
          aria-describedby="orphan-recovery-modal-desc orphan-recovery-modal-note"
          tabindex="-1"
          cdkTrapFocus
          [cdkTrapFocusAutoCapture]="true"
          class="w-full max-w-xl rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-status-warn-border)] shadow-[var(--lsm-shadow-card)] overflow-hidden"
        >
          <div class="p-5 border-b border-[var(--lsm-border-subtle)] flex items-start gap-3">
            <div
              class="w-10 h-10 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-status-warn-bg)] text-[var(--lsm-status-warn)] border border-[var(--lsm-status-warn-border)] flex items-center justify-center shrink-0"
            >
              <lsm-icon name="warning" [size]="20" />
            </div>
            <div class="flex flex-col gap-1">
              <h2
                id="orphan-recovery-modal-title"
                class="m-0 text-base font-semibold text-[var(--lsm-ink-primary)]"
              >
                Instâncias remanescentes detectadas
              </h2>
              <p
                id="orphan-recovery-modal-desc"
                class="m-0 text-xs text-[var(--lsm-ink-secondary)] leading-relaxed"
              >
                O aplicativo detectou processos <code class="font-mono-tabular">llama-server</code>
                iniciados anteriormente que continuam em execução após um encerramento abrupto.
                Escolha reassumir o controle ou encerrá-los.
              </p>
            </div>
          </div>

          <div class="p-5 flex flex-col gap-3 max-h-72 overflow-y-auto">
            @for (orphan of store.orphans(); track orphan.profile_id) {
              <div
                class="p-3.5 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-bg)] border border-[var(--lsm-border-subtle)] flex flex-col sm:flex-row sm:items-center justify-between gap-3"
              >
                <div class="min-w-0 flex flex-col gap-1.5">
                  <div class="text-sm font-semibold text-[var(--lsm-ink-primary)] truncate">
                    {{ orphan.profile_name }}
                  </div>
                  <div class="flex flex-wrap items-center gap-2">
                    <span class="font-mono-tabular text-xs text-[var(--lsm-ink-tertiary)]">
                      PID {{ orphan.pid }} • Porta {{ orphan.port }}
                    </span>
                    <lsm-status-pill
                      [label]="orphan.healthy ? '/health OK' : '/health Sem resposta'"
                      [tone]="orphan.healthy ? 'active' : 'warn'"
                      [icon]="orphan.healthy ? 'check_circle' : 'warning'"
                    />
                  </div>
                </div>

                <div class="flex flex-wrap items-center gap-2 shrink-0">
                  <lsm-action-button
                    variant="danger"
                    testId="btn-terminate-orphan"
                    (pressed)="store.resolveOrphan(orphan.profile_id, 'terminate')"
                  >
                    Encerrar
                  </lsm-action-button>
                  <lsm-action-button
                    variant="primary"
                    testId="btn-reattach-orphan"
                    (pressed)="store.resolveOrphan(orphan.profile_id, 'reattach')"
                  >
                    Reassumir controle
                  </lsm-action-button>
                </div>
              </div>
            }

            <div
              id="orphan-recovery-modal-note"
              class="p-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-chip)] flex items-start gap-2.5 text-xs text-[var(--lsm-ink-tertiary)]"
            >
              <lsm-icon name="info" [size]="18" class="text-[var(--lsm-primary)] mt-0.5" />
              <span>
                Perfis marcados com <strong>Iniciar com o app</strong> são reassumidos
                automaticamente por PID e horário de criação, sem exigir confirmação neste modal.
              </span>
            </div>
          </div>
        </div>
      </div>
    }
  `,
})
export class OrphanRecoveryModalComponent {
  readonly store = inject(InstancesStore);
}
