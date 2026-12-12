import { ChangeDetectionStrategy, Component, input, output } from '@angular/core';
import { ActionButtonComponent } from './action-button.component';
import { IconComponent } from './icon.component';

/**
 * Estado vazio padronizado com hierarquia de heading configurável e suporte a CTA claro.
 */
@Component({
  selector: 'lsm-empty-state',
  standalone: true,
  imports: [IconComponent, ActionButtonComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    class: 'block w-full',
  },
  template: `
    <section
      class="w-full rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-dashed border-[var(--lsm-border-control)] px-6 py-10 flex flex-col items-center justify-center text-center gap-3"
    >
      <div
        class="w-12 h-12 rounded-full bg-[var(--lsm-surface-subtle)] text-[var(--lsm-primary)] flex items-center justify-center shrink-0"
      >
        <lsm-icon [name]="icon()" [size]="24" />
      </div>

      <div class="flex flex-col gap-1 max-w-md">
        @switch (headingLevel()) {
          @case (2) {
            <h2 class="m-0 text-base font-semibold text-[var(--lsm-ink-primary)]">{{ title() }}</h2>
          }
          @case (4) {
            <h4 class="m-0 text-base font-semibold text-[var(--lsm-ink-primary)]">{{ title() }}</h4>
          }
          @default {
            <h3 class="m-0 text-base font-semibold text-[var(--lsm-ink-primary)]">{{ title() }}</h3>
          }
        }
        <p class="m-0 text-sm text-[var(--lsm-ink-secondary)] leading-relaxed">
          {{ description() }}
        </p>
      </div>

      @if (ctaLabel()) {
        <div class="mt-2 flex flex-wrap items-center justify-center gap-2">
          <lsm-action-button variant="primary" (pressed)="ctaClick.emit()">
            {{ ctaLabel() }}
          </lsm-action-button>
          <ng-content />
        </div>
      } @else {
        <div class="mt-1 flex flex-wrap items-center justify-center gap-2 empty:hidden">
          <ng-content />
        </div>
      }
    </section>
  `,
})
export class EmptyStateComponent {
  /** Nome do ícone em Material Icons. */
  readonly icon = input.required<string>();

  /** Título curto exibido em destaque. */
  readonly title = input.required<string>();

  /** Descrição orientativa para o próximo passo do usuário. */
  readonly description = input.required<string>();

  /** Nível semântico do heading (`2`, `3` ou `4`; padrão `3`). */
  readonly headingLevel = input<2 | 3 | 4>(3);

  /** Rótulo opcional do botão de ação primário. */
  readonly ctaLabel = input<string | undefined>(undefined);

  /** Emitido quando o usuário aciona o botão `ctaLabel`. */
  readonly ctaClick = output<void>();
}
