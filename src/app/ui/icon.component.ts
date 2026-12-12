import { ChangeDetectionStrategy, Component, input } from '@angular/core';

/**
 * Primitiva de ícone vetorial offline usando a fonte bundlada `Material Icons`.
 * Mantém `aria-hidden="true"` por padrão para ícones decorativos.
 */
@Component({
  selector: 'lsm-icon',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    class: 'inline-flex items-center justify-center shrink-0',
  },
  template: `
    <span
      class="material-icons inline-flex items-center justify-center select-none leading-none"
      [style.font-size.px]="size()"
      [style.width.px]="size()"
      [style.height.px]="size()"
      [attr.aria-hidden]="ariaLabel() ? null : 'true'"
      [attr.role]="ariaLabel() ? 'img' : null"
      [attr.aria-label]="ariaLabel() || null"
    >
      {{ name() }}
    </span>
  `,
})
export class IconComponent {
  /** Nome do glifo em Material Icons (ex.: `play_arrow`, `warning`, `settings`). */
  readonly name = input.required<string>();

  /** Tamanho quadrado em pixels (padrão 20 px). */
  readonly size = input<number>(20);

  /** Rótulo acessível opcional; quando omitido, o ícone fica oculto a leitores de tela. */
  readonly ariaLabel = input<string | undefined>(undefined);
}
