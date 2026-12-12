import { ChangeDetectionStrategy, Component, computed, input } from '@angular/core';

export interface MetricBarSegment {
  /** Rótulo exibido na legenda textual e descrição acessível. */
  label: string;
  /** Fração normalizada de `0` a `1` ocupada pelo segmento. */
  ratio: number;
  /** Nome do token CSS `--lsm-*` (ou expressão `var(--lsm-*)`) para preenchimento do segmento. */
  colorToken: string;
}

interface NormalizedSegment {
  label: string;
  widthPercent: number;
  displayPercent: number;
  colorValue: string;
}

function resolveColorToken(token: string): string {
  const trimmed = token.trim();
  if (trimmed.startsWith('var(')) {
    return trimmed;
  }
  const varName = trimmed.startsWith('--') ? trimmed : `--${trimmed}`;
  return `var(${varName})`;
}

/**
 * Barra de métrica segmentada com `role="progressbar"` e legenda textual acessível.
 */
@Component({
  selector: 'lsm-metric-bar',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    class: 'block w-full',
  },
  template: `
    <div class="flex flex-col gap-1.5 w-full">
      <div class="flex items-baseline justify-between gap-3 text-xs">
        <span class="font-medium text-[var(--lsm-ink-primary)]">{{ label() }}</span>
        <span class="font-mono-tabular text-[var(--lsm-ink-tertiary)]">{{ totalLabel() }}</span>
      </div>

      <div
        role="progressbar"
        aria-valuemin="0"
        aria-valuemax="100"
        [attr.aria-valuenow]="usedPercent()"
        [attr.aria-valuetext]="totalLabel()"
        [attr.aria-label]="ariaDescription()"
        class="w-full h-2.5 rounded-full bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-subtle)] overflow-hidden flex"
      >
        @for (seg of normalizedSegments(); track seg.label) {
          @if (seg.widthPercent > 0) {
            <div
              class="h-full transition-[width] duration-300 first:rounded-l-full last:rounded-r-full"
              [style.width.%]="seg.widthPercent"
              [style.background-color]="seg.colorValue"
            ></div>
          }
        }
      </div>

      @if (normalizedSegments().length > 0) {
        <ul class="flex flex-wrap items-center gap-x-4 gap-y-1 list-none m-0 p-0 text-xs text-[var(--lsm-ink-secondary)]">
          @for (seg of normalizedSegments(); track seg.label) {
            <li class="inline-flex items-center gap-1.5">
              <span
                class="w-2.5 h-2.5 rounded-full shrink-0"
                [style.background-color]="seg.colorValue"
                aria-hidden="true"
              ></span>
              <span>{{ seg.label }}</span>
              <span class="font-mono-tabular text-[var(--lsm-ink-tertiary)]">
                {{ seg.displayPercent }}%
              </span>
            </li>
          }
        </ul>
      }
    </div>
  `,
})
export class MetricBarComponent {
  /** Rótulo principal da métrica (ex.: `VRAM`, `RAM`). */
  readonly label = input.required<string>();

  /** Texto de totalização exibido à direita (ex.: `14,2 / 24,0 GB`). */
  readonly totalLabel = input.required<string>();

  /** Segmentos proporcionais da barra. */
  readonly segments = input<readonly MetricBarSegment[]>([]);

  protected readonly normalizedSegments = computed<NormalizedSegment[]>(() => {
    const raw = this.segments().map((seg) => ({
      label: seg.label,
      ratio: Number.isFinite(seg.ratio) ? Math.max(0, Math.min(1, seg.ratio)) : 0,
      colorValue: resolveColorToken(seg.colorToken),
    }));

    const totalRatio = raw.reduce((acc, item) => acc + item.ratio, 0);
    const scale = totalRatio > 1 ? 1 / totalRatio : 1;

    return raw.map((item) => ({
      label: item.label,
      widthPercent: Number((item.ratio * scale * 100).toFixed(2)),
      displayPercent: Math.round(item.ratio * 100),
      colorValue: item.colorValue,
    }));
  });

  protected readonly usedPercent = computed(() => {
    const sum = this.normalizedSegments().reduce((acc, seg) => acc + seg.widthPercent, 0);
    return Math.min(100, Math.round(sum));
  });

  protected readonly ariaDescription = computed(() => {
    const summary = this.normalizedSegments()
      .map((seg) => `${seg.label}: ${seg.displayPercent}%`)
      .join(', ');
    return summary
      ? `${this.label()}: ${this.totalLabel()} (${summary})`
      : `${this.label()}: ${this.totalLabel()}`;
  });
}
