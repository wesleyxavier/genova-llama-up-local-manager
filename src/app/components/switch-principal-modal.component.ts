import { CdkTrapFocus } from '@angular/cdk/a11y';
import { ChangeDetectionStrategy, Component, input, output } from '@angular/core';
import { ActionButtonComponent } from '../ui/action-button.component';
import { IconComponent } from '../ui/icon.component';

/**
 * Modal de confirmação exibido pela interface ao tentar ativar um perfil `principal`
 * enquanto outro perfil `principal` está em execução.
 */
@Component({
  selector: 'app-switch-principal-modal',
  standalone: true,
  imports: [CdkTrapFocus, ActionButtonComponent, IconComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (open()) {
      <div
        data-testid="switch-principal-modal"
        class="fixed inset-0 z-50 bg-[color-mix(in_srgb,var(--lsm-ink-primary)_32%,transparent)] backdrop-blur-xs flex items-center justify-center p-4"
        (click)="onBackdropClick($event)"
      >
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="switch-principal-modal-title"
          aria-describedby="switch-principal-modal-desc switch-principal-modal-note"
          tabindex="-1"
          cdkTrapFocus
          [cdkTrapFocusAutoCapture]="true"
          (keydown.escape)="onCancel()"
          class="w-full max-w-lg rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] overflow-hidden"
        >
          <div
            class="p-5 border-b border-[var(--lsm-border-subtle)] flex items-start justify-between gap-3"
          >
            <div class="flex items-start gap-3">
              <div
                class="w-10 h-10 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface-subtle)] text-[var(--lsm-primary)] border border-[var(--lsm-border-chip)] flex items-center justify-center shrink-0"
              >
                <lsm-icon name="swap_horiz" [size]="20" />
              </div>
              <div class="flex flex-col gap-1">
                <h2
                  id="switch-principal-modal-title"
                  class="m-0 text-base font-semibold text-[var(--lsm-ink-primary)]"
                >
                  Trocar para {{ targetProfileName() }}?
                </h2>
                <p
                  id="switch-principal-modal-desc"
                  class="m-0 text-xs text-[var(--lsm-ink-secondary)] leading-relaxed"
                >
                  Apenas um perfil Principal pode ficar ativo por vez. O perfil abaixo será parado
                  antes da ativação do novo modelo, sem afetar Auxiliar e Embedding ativos.
                </p>
              </div>
            </div>

            <lsm-action-button
              variant="ghost"
              [iconOnly]="true"
              icon="close"
              ariaLabel="Cancelar troca de perfil principal"
              [disabled]="busy()"
              (pressed)="onCancel()"
            />
          </div>

          <div class="p-5 flex flex-col gap-3">
            <div
              class="p-3.5 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-bg)] border border-[var(--lsm-border-subtle)] flex items-center justify-between gap-3"
            >
              <div class="min-w-0">
                <span
                  class="block text-[11px] font-medium uppercase tracking-wide text-[var(--lsm-ink-secondary)]"
                >
                  Principal ativo a ser parado
                </span>
                <span
                  class="block text-sm font-semibold text-[var(--lsm-ink-primary)] truncate mt-0.5"
                >
                  {{ activePrincipalName() }}
                </span>
              </div>
              @if (activePrincipalPort() !== null) {
                <span
                  class="font-mono-tabular text-xs px-2.5 py-1 rounded-[var(--lsm-radius-chip)] bg-[var(--lsm-surface-subtle)] text-[var(--lsm-ink-tertiary)] border border-[var(--lsm-border-chip)] shrink-0"
                >
                  Porta {{ activePrincipalPort() }}
                </span>
              }
            </div>

            <div
              id="switch-principal-modal-note"
              class="p-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-chip)] flex items-start gap-2.5 text-xs text-[var(--lsm-ink-tertiary)]"
            >
              <lsm-icon name="info" [size]="18" class="text-[var(--lsm-primary)] mt-0.5" />
              <span>Pela API a troca é direta, sem este modal.</span>
            </div>
          </div>

          <div
            class="px-5 py-4 bg-[var(--lsm-bg)] border-t border-[var(--lsm-border-subtle)] flex flex-wrap items-center justify-end gap-2"
          >
            <lsm-action-button
              variant="secondary"
              testId="btn-cancel-switch-principal"
              [disabled]="busy()"
              (pressed)="onCancel()"
            >
              Cancelar
            </lsm-action-button>
            <lsm-action-button
              variant="primary"
              testId="btn-confirm-switch-principal"
              [disabled]="busy()"
              (pressed)="confirmed.emit()"
            >
              Parar e ativar
            </lsm-action-button>
          </div>
        </div>
      </div>
    }
  `,
})
export class SwitchPrincipalModalComponent {
  /** Controla a exibição do diálogo quando não gerenciado externamente por `@if`. */
  readonly open = input<boolean>(true);

  /** Nome do perfil Principal que o usuário solicitou ativar. */
  readonly targetProfileName = input.required<string>();

  /** Nome do perfil Principal atualmente em execução que será parado. */
  readonly activePrincipalName = input.required<string>();

  /** Porta opcional do perfil Principal atualmente ativo. */
  readonly activePrincipalPort = input<number | null>(null);

  /** Desabilita botões enquanto a troca está em andamento. */
  readonly busy = input<boolean>(false);

  /** Emitido quando o usuário confirma `Parar e ativar`. */
  readonly confirmed = output<void>();

  /** Emitido quando o usuário cancela pelo botão, tecla Escape ou clique no fundo. */
  readonly cancelled = output<void>();

  protected onCancel(): void {
    if (!this.busy()) {
      this.cancelled.emit();
    }
  }

  protected onBackdropClick(event: MouseEvent): void {
    if (event.target === event.currentTarget) {
      this.onCancel();
    }
  }
}
