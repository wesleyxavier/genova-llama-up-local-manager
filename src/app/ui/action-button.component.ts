import {
  ChangeDetectionStrategy,
  Component,
  computed,
  effect,
  input,
  isDevMode,
  output,
} from '@angular/core';
import { IconComponent } from './icon.component';

export type ActionButtonVariant = 'primary' | 'secondary' | 'danger' | 'ghost';

const VARIANT_CLASSES: Record<ActionButtonVariant, string> = {
  primary:
    'bg-[var(--lsm-primary)] text-[var(--lsm-on-primary)] border-transparent ' +
    'enabled:hover:bg-[var(--lsm-primary-hover)]',
  secondary:
    'bg-[var(--lsm-surface)] text-[var(--lsm-ink-primary)] border-[var(--lsm-border-control)] ' +
    'enabled:hover:bg-[var(--lsm-surface-subtle)]',
  danger:
    'bg-[var(--lsm-status-error-bg)] text-[var(--lsm-status-error)] border-[var(--lsm-status-error-border)] ' +
    'enabled:hover:bg-[var(--lsm-status-error)] enabled:hover:text-[var(--lsm-on-primary)] ' +
    'enabled:hover:border-transparent',
  ghost:
    'bg-transparent text-[var(--lsm-ink-tertiary)] border-transparent ' +
    'enabled:hover:bg-[var(--lsm-surface-subtle)] enabled:hover:text-[var(--lsm-ink-primary)]',
};

/**
 * Botão acessível padrão v2.0.0 com altura mínima de 40 px e foco visível WCAG 2.1 AA.
 */
@Component({
  selector: 'lsm-action-button',
  standalone: true,
  imports: [IconComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    class: 'inline-flex',
  },
  template: `
    <button
      [type]="type()"
      [disabled]="disabled()"
      [class]="buttonClasses()"
      [attr.aria-label]="ariaLabel() || null"
      [attr.data-testid]="testId() || null"
      (click)="handleClick($event)"
    >
      @if (icon(); as iconName) {
        <lsm-icon [name]="iconName" [size]="18" />
      }
      @if (!iconOnly()) {
        <ng-content />
      }
    </button>
  `,
})
export class ActionButtonComponent {
  /** Estilo visual do botão. */
  readonly variant = input<ActionButtonVariant>('secondary');

  /** Modo compacto apenas com ícone; exige `ariaLabel` preenchido. */
  readonly iconOnly = input<boolean>(false);

  /** Rótulo acessível; obrigatório quando `iconOnly` é verdadeiro. */
  readonly ariaLabel = input<string | undefined>(undefined);

  /** Desabilita interação e reduz contraste visual conforme estado inativo. */
  readonly disabled = input<boolean>(false);

  /** Tipo nativo do elemento `<button>`. */
  readonly type = input<'button' | 'submit' | 'reset'>('button');

  /** Ícone opcional renderizado à esquerda do rótulo ou centralizado em `iconOnly`. */
  readonly icon = input<string | undefined>(undefined);

  /** Identificador de teste E2E propagado para `data-testid` no `<button>`. */
  readonly testId = input<string | undefined>(undefined);

  /** Emitido ao clicar quando o botão não está desabilitado. */
  readonly pressed = output<MouseEvent>();

  protected readonly buttonClasses = computed(() => {
    const base =
      'inline-flex items-center justify-center gap-2 min-h-[var(--lsm-control-height)] ' +
      'rounded-[var(--lsm-radius-control)] border text-sm font-medium leading-none ' +
      'transition-colors select-none cursor-pointer ' +
      'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--lsm-primary)] ' +
      'disabled:opacity-50 disabled:cursor-not-allowed';

    const sizing = this.iconOnly() ? 'w-[var(--lsm-control-height)] p-0' : 'px-3.5 py-2';
    return `${base} ${sizing} ${VARIANT_CLASSES[this.variant()]}`;
  });

  constructor() {
    effect(() => {
      if (isDevMode() && this.iconOnly() && !this.ariaLabel()?.trim()) {
        console.warn('lsm-action-button: ariaLabel é obrigatório quando iconOnly=true.');
      }
    });
  }

  protected handleClick(event: MouseEvent): void {
    if (this.disabled()) {
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    this.pressed.emit(event);
  }
}
