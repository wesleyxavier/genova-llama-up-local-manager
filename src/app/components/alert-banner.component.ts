import { ChangeDetectionStrategy, Component, inject, input } from '@angular/core';
import { InstancesStore } from '../services/instances.store';
import { AlertKind, AppAlert } from '../types/ipc';
import { ActionButtonComponent } from '../ui/action-button.component';
import { IconComponent } from '../ui/icon.component';
import { StatusPillComponent, StatusPillTone } from '../ui/status-pill.component';

interface AlertStyleMeta {
  pillLabel: string;
  pillTone: StatusPillTone;
  pillIcon: string;
  containerClass: string;
  stripeClass: string;
  iconBoxClass: string;
}

const ALERT_META: Record<AlertKind, AlertStyleMeta> = {
  context_limit_exceeded: {
    pillLabel: 'Estouro de Contexto',
    pillTone: 'warn',
    pillIcon: 'warning',
    containerClass: 'bg-[var(--lsm-status-warn-bg)] border-[var(--lsm-status-warn-border)]',
    stripeClass: 'bg-[var(--lsm-status-warn)]',
    iconBoxClass:
      'bg-[var(--lsm-surface)] text-[var(--lsm-status-warn)] border-[var(--lsm-status-warn-border)]',
  },
  vram_blocked: {
    pillLabel: 'Aviso de VRAM',
    pillTone: 'warn',
    pillIcon: 'memory',
    containerClass: 'bg-[var(--lsm-status-warn-bg)] border-[var(--lsm-status-warn-border)]',
    stripeClass: 'bg-[var(--lsm-status-warn)]',
    iconBoxClass:
      'bg-[var(--lsm-surface)] text-[var(--lsm-status-warn)] border-[var(--lsm-status-warn-border)]',
  },
  restart_exhausted: {
    pillLabel: 'Falha Permanente (5/5)',
    pillTone: 'error',
    pillIcon: 'error',
    containerClass: 'bg-[var(--lsm-status-error-bg)] border-[var(--lsm-status-error-border)]',
    stripeClass: 'bg-[var(--lsm-status-error)]',
    iconBoxClass:
      'bg-[var(--lsm-surface)] text-[var(--lsm-status-error)] border-[var(--lsm-status-error-border)]',
  },
  error: {
    pillLabel: 'Erro de Execução',
    pillTone: 'error',
    pillIcon: 'error',
    containerClass: 'bg-[var(--lsm-status-error-bg)] border-[var(--lsm-status-error-border)]',
    stripeClass: 'bg-[var(--lsm-status-error)]',
    iconBoxClass:
      'bg-[var(--lsm-surface)] text-[var(--lsm-status-error)] border-[var(--lsm-status-error-border)]',
  },
};

/**
 * Banner de alertas no topo das telas Instâncias e Logs em tema claro acessível.
 */
@Component({
  selector: 'app-alert-banner',
  standalone: true,
  imports: [ActionButtonComponent, IconComponent, StatusPillComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <section aria-label="Alertas ativos" class="flex flex-col gap-3">
      @for (alert of alerts(); track alert.id) {
        @let meta = metaFor(alert.kind);
        <div
          data-testid="alert-banner"
          [attr.role]="alert.kind === 'vram_blocked' ? 'status' : 'alert'"
          [attr.aria-labelledby]="'alert-title-' + alert.id"
          class="relative overflow-hidden rounded-[var(--lsm-radius-card)] border p-4 flex flex-col lg:flex-row lg:items-center justify-between gap-3 shadow-[var(--lsm-shadow-card)]"
          [class]="meta.containerClass"
        >
          <div
            class="absolute left-0 top-0 bottom-0 w-1.5"
            [class]="meta.stripeClass"
            aria-hidden="true"
          ></div>

          <div class="flex items-start gap-3 pl-2 min-w-0">
            <div
              class="w-9 h-9 rounded-[var(--lsm-radius-control)] border flex items-center justify-center shrink-0"
              [class]="meta.iconBoxClass"
            >
              <lsm-icon [name]="meta.pillIcon" [size]="20" />
            </div>

            <div class="flex flex-col gap-1 min-w-0">
              <div class="flex flex-wrap items-center gap-2">
                <lsm-status-pill
                  [id]="'alert-title-' + alert.id"
                  [label]="meta.pillLabel"
                  [tone]="meta.pillTone"
                  [icon]="meta.pillIcon"
                />
                <span class="font-mono-tabular text-xs text-[var(--lsm-ink-tertiary)]">
                  {{ alert.profile_name }} • Porta {{ alert.port }} •
                  {{ formatTime(alert.timestamp_utc) }}
                </span>
              </div>

              <p class="m-0 text-sm font-medium text-[var(--lsm-ink-primary)] leading-snug">
                {{ alert.message }}
              </p>

              @if (alert.guidance) {
                <p class="m-0 text-xs text-[var(--lsm-ink-tertiary)] leading-relaxed">
                  {{ alert.guidance }}
                </p>
              }
            </div>
          </div>

          <div class="flex flex-wrap items-center gap-2 shrink-0 pl-2 lg:pl-0">
            @if (alert.kind === 'context_limit_exceeded' && alert.suggested_context_size) {
              <lsm-action-button
                variant="primary"
                testId="btn-increase-ctx-restart"
                (pressed)="
                  store.increaseContextAndRestart(alert.profile_id, alert.suggested_context_size!)
                "
              >
                Aumentar para {{ alert.suggested_context_size }} e reiniciar
              </lsm-action-button>
              <lsm-action-button
                variant="secondary"
                (pressed)="store.eraseKvCache(alert.profile_id)"
              >
                Limpar KV Cache
              </lsm-action-button>
            }

            <lsm-action-button variant="secondary" (pressed)="store.openShellFor(alert.profile_id)">
              Ver Shell
            </lsm-action-button>

            <lsm-action-button
              variant="secondary"
              (pressed)="store.openProfileEditor(alert.profile_id)"
            >
              Ajustar perfil
            </lsm-action-button>

            <lsm-action-button
              variant="ghost"
              [iconOnly]="true"
              icon="close"
              ariaLabel="Dispensar alerta"
              (pressed)="store.acknowledgeAlert(alert.id)"
            />
          </div>
        </div>
      }
    </section>
  `,
})
export class AlertBannerComponent {
  readonly store = inject(InstancesStore);
  readonly alerts = input.required<AppAlert[]>();

  protected metaFor(kind: AlertKind): AlertStyleMeta {
    return ALERT_META[kind] ?? ALERT_META.error;
  }

  formatTime(iso: string): string {
    const d = new Date(iso);
    return Number.isNaN(d.getTime()) ? iso : d.toLocaleTimeString('pt-BR');
  }
}
