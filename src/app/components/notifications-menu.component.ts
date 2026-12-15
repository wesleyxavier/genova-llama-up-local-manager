import {
  ChangeDetectionStrategy,
  Component,
  computed,
  ElementRef,
  inject,
  signal,
} from '@angular/core';
import { InstancesStore } from '../services/instances.store';
import { AlertKind, AppAlert } from '../types/ipc';
import { ActionButtonComponent } from '../ui/action-button.component';
import { IconComponent } from '../ui/icon.component';

interface AlertStyleMeta {
  label: string;
  icon: string;
  stripeClass: string;
  iconClass: string;
}

const WARN: Pick<AlertStyleMeta, 'stripeClass' | 'iconClass'> = {
  stripeClass: 'bg-[var(--lsm-status-warn)]',
  iconClass: 'text-[var(--lsm-status-warn)]',
};
const ERROR: Pick<AlertStyleMeta, 'stripeClass' | 'iconClass'> = {
  stripeClass: 'bg-[var(--lsm-status-error)]',
  iconClass: 'text-[var(--lsm-status-error)]',
};

const ALERT_META: Record<AlertKind, AlertStyleMeta> = {
  context_limit_exceeded: { label: 'Estouro de Contexto', icon: 'warning', ...WARN },
  vram_blocked: { label: 'Aviso de VRAM', icon: 'memory', ...WARN },
  restart_exhausted: { label: 'Falha Permanente (5/5)', icon: 'error', ...ERROR },
  error: { label: 'Erro de Execução', icon: 'error', ...ERROR },
};

/**
 * Sino de notificações na barra superior: concentra os alertas em um menu suspenso,
 * com contador e opção de dispensar um a um ou todos de uma vez.
 */
@Component({
  selector: 'app-notifications-menu',
  standalone: true,
  imports: [ActionButtonComponent, IconComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    class: 'relative inline-flex',
    '(document:click)': 'onDocumentClick($event)',
    '(document:keydown.escape)': 'close()',
  },
  template: `
    <button
      type="button"
      data-testid="btn-notifications"
      aria-haspopup="dialog"
      [attr.aria-expanded]="open()"
      [attr.aria-label]="ariaLabel()"
      (click)="toggle()"
      class="relative min-h-[var(--lsm-control-height)] w-10 rounded-[var(--lsm-radius-control)] border border-transparent inline-flex items-center justify-center text-[var(--lsm-ink-secondary)] hover:bg-[var(--lsm-surface-subtle)] hover:text-[var(--lsm-ink-primary)] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--lsm-primary)]"
    >
      <lsm-icon [name]="count() > 0 ? 'notifications_active' : 'notifications_none'" [size]="20" />
      @if (count() > 0) {
        <span
          data-testid="notifications-badge"
          class="absolute -top-0.5 -right-0.5 min-w-[18px] h-[18px] px-1 rounded-full bg-[var(--lsm-status-error)] text-[var(--lsm-on-primary)] text-[10px] font-semibold leading-[18px] text-center"
        >
          {{ count() > 99 ? '99+' : count() }}
        </span>
      }
    </button>

    @if (open()) {
      <div
        role="dialog"
        aria-label="Notificações"
        data-testid="notifications-panel"
        class="absolute right-0 top-full mt-2 z-50 w-[420px] max-w-[92vw] max-h-[70vh] flex flex-col rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] overflow-hidden"
      >
        <div
          class="px-3.5 py-2.5 border-b border-[var(--lsm-border-subtle)] flex items-center justify-between gap-2 shrink-0"
        >
          <span class="text-[13px] font-semibold text-[var(--lsm-ink-primary)]">
            Notificações
            @if (count() > 0) {
              <span class="font-mono-tabular text-[var(--lsm-ink-secondary)]">({{ count() }})</span>
            }
          </span>
          @if (count() > 0) {
            <lsm-action-button
              variant="secondary"
              icon="done_all"
              testId="btn-notifications-clear"
              (pressed)="clearAll()"
            >
              Limpar todas
            </lsm-action-button>
          }
        </div>

        <div class="overflow-y-auto flex-1 min-h-0">
          @for (alert of alerts(); track alert.id) {
            @let meta = metaFor(alert.kind);
            <article
              data-testid="alert-item"
              class="relative pl-4 pr-3 py-3 border-b border-[var(--lsm-border-subtle)] last:border-b-0 flex flex-col gap-2"
            >
              <div
                class="absolute left-0 top-0 bottom-0 w-1"
                [class]="meta.stripeClass"
                aria-hidden="true"
              ></div>

              <div class="flex items-start justify-between gap-2">
                <div class="flex items-start gap-2 min-w-0">
                  <span class="mt-0.5 shrink-0" [class]="meta.iconClass">
                    <lsm-icon [name]="meta.icon" [size]="18" />
                  </span>
                  <div class="flex flex-col gap-0.5 min-w-0">
                    <span class="text-xs font-semibold" [class]="meta.iconClass">
                      {{ meta.label }}
                    </span>
                    <span class="font-mono-tabular text-[11px] text-[var(--lsm-ink-tertiary)]">
                      {{ alert.profile_name }} • Porta {{ alert.port }} •
                      {{ formatTime(alert.timestamp_utc) }}
                    </span>
                    <p class="m-0 mt-1 text-[13px] text-[var(--lsm-ink-primary)] leading-snug">
                      {{ alert.message }}
                    </p>
                    @if (alert.guidance) {
                      <p class="m-0 text-xs text-[var(--lsm-ink-tertiary)] leading-relaxed">
                        {{ alert.guidance }}
                      </p>
                    }
                  </div>
                </div>
                <lsm-action-button
                  variant="ghost"
                  [iconOnly]="true"
                  icon="close"
                  ariaLabel="Dispensar notificação"
                  (pressed)="store.acknowledgeAlert(alert.id)"
                />
              </div>

              <div class="flex flex-wrap items-center gap-2 pl-7">
                @if (alert.kind === 'context_limit_exceeded' && alert.suggested_context_size) {
                  <lsm-action-button
                    variant="primary"
                    testId="btn-increase-ctx-restart"
                    (pressed)="
                      store.increaseContextAndRestart(
                        alert.profile_id,
                        alert.suggested_context_size!
                      )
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
                <lsm-action-button variant="secondary" (pressed)="goToShell(alert)">
                  Ver Shell
                </lsm-action-button>
                <lsm-action-button variant="secondary" (pressed)="goToProfile(alert)">
                  Ajustar perfil
                </lsm-action-button>
              </div>
            </article>
          } @empty {
            <p class="m-0 px-4 py-8 text-center text-[13px] text-[var(--lsm-ink-secondary)]">
              Nenhuma notificação.
            </p>
          }
        </div>
      </div>
    }
  `,
})
export class NotificationsMenuComponent {
  readonly store = inject(InstancesStore);
  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);

  readonly open = signal(false);
  readonly alerts = this.store.unacknowledgedAlerts;
  readonly count = computed(() => this.alerts().length);
  readonly ariaLabel = computed(() =>
    this.count() > 0 ? `Notificações: ${this.count()} não lidas` : 'Notificações: nenhuma',
  );

  protected metaFor(kind: AlertKind): AlertStyleMeta {
    return ALERT_META[kind] ?? ALERT_META.error;
  }

  toggle(): void {
    this.open.update((v) => !v);
  }

  close(): void {
    this.open.set(false);
  }

  onDocumentClick(event: Event): void {
    if (this.open() && !this.host.nativeElement.contains(event.target as Node)) {
      this.close();
    }
  }

  async clearAll(): Promise<void> {
    await this.store.acknowledgeAllAlerts();
    this.close();
  }

  goToShell(alert: AppAlert): void {
    this.close();
    this.store.openShellFor(alert.profile_id);
  }

  goToProfile(alert: AppAlert): void {
    this.close();
    this.store.openProfileEditor(alert.profile_id);
  }

  formatTime(iso: string): string {
    const d = new Date(iso);
    return Number.isNaN(d.getTime()) ? iso : d.toLocaleTimeString('pt-BR');
  }
}
