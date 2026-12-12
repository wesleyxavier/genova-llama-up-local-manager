import { ChangeDetectionStrategy, Component, computed, input } from '@angular/core';
import { IconComponent } from './icon.component';

export type StatusPillTone = 'neutral' | 'active' | 'warn' | 'error' | 'primary';

const TONE_CLASSES: Record<StatusPillTone, string> = {
  neutral:
    'bg-[var(--lsm-surface-subtle)] text-[var(--lsm-ink-tertiary)] border-[var(--lsm-border-chip)]',
  active:
    'bg-[color-mix(in_srgb,var(--lsm-status-active)_8%,var(--lsm-surface))] ' +
    'text-[var(--lsm-status-active)] ' +
    'border-[color-mix(in_srgb,var(--lsm-status-active)_25%,var(--lsm-surface))]',
  warn:
    'bg-[var(--lsm-status-warn-bg)] text-[var(--lsm-status-warn)] border-[var(--lsm-status-warn-border)]',
  error:
    'bg-[var(--lsm-status-error-bg)] text-[var(--lsm-status-error)] border-[var(--lsm-status-error-border)]',
  primary: 'bg-[var(--lsm-surface-subtle)] text-[var(--lsm-primary)] border-[var(--lsm-border-control)]',
};

const DEFAULT_ICON_BY_TONE: Partial<Record<StatusPillTone, string>> = {
  warn: 'warning',
  error: 'error',
};

/**
 * Selo semântico de status que combina indicador visual (ícone ou ponto cheio/vazado) e texto.
 */
@Component({
  selector: 'lsm-status-pill',
  standalone: true,
  imports: [IconComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    class: 'inline-flex',
  },
  template: `
    <span [class]="pillClasses()">
      @if (resolvedIcon(); as iconName) {
        <lsm-icon [name]="iconName" [size]="14" />
      } @else if (tone() === 'neutral') {
        <span
          class="w-2 h-2 rounded-full border-2 border-[var(--lsm-status-stopped)] bg-transparent shrink-0"
          aria-hidden="true"
        ></span>
      } @else if (tone() === 'primary') {
        <span
          class="w-2 h-2 rounded-full bg-[var(--lsm-primary)] ring-2 ring-[var(--lsm-border-control)] shrink-0"
          aria-hidden="true"
        ></span>
      } @else {
        <span
          class="w-2 h-2 rounded-full bg-[var(--lsm-status-active)] shrink-0"
          aria-hidden="true"
        ></span>
      }
      <span>{{ label() }}</span>
    </span>
  `,
})
export class StatusPillComponent {
  /** Texto descritivo do estado exibido no selo. */
  readonly label = input.required<string>();

  /** Tom semântico do estado. */
  readonly tone = input<StatusPillTone>('neutral');

  /** Ícone opcional para substituir o indicador padrão do tom. */
  readonly icon = input<string | undefined>(undefined);

  protected readonly resolvedIcon = computed(() => {
    const custom = this.icon()?.trim();
    if (custom) {
      return custom;
    }
    return DEFAULT_ICON_BY_TONE[this.tone()];
  });

  protected readonly pillClasses = computed(() => {
    const base =
      'inline-flex items-center gap-1.5 px-2.5 py-1 rounded-[var(--lsm-radius-chip)] ' +
      'border text-xs font-medium leading-none whitespace-nowrap';
    return `${base} ${TONE_CLASSES[this.tone()]}`;
  });
}
