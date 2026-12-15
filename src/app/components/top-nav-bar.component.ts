import {
  afterNextRender,
  ChangeDetectionStrategy,
  Component,
  computed,
  DestroyRef,
  ElementRef,
  inject,
  signal,
  viewChild,
  viewChildren,
} from '@angular/core';
import { InstancesStore, NavTab } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import { IconComponent } from '../ui/icon.component';
import { NotificationsMenuComponent } from './notifications-menu.component';
import { StatusPillComponent, StatusPillTone } from '../ui/status-pill.component';

interface NavItem {
  readonly id: NavTab;
  readonly label: string;
  readonly icon: string;
}

const COMPACT_BREAKPOINT_PX = 720;
const BYTES_PER_GIB = 1024 ** 3;

/**
 * Barra superior integrada à barra de título própria do aplicativo (v2.0.0).
 * Reúne marca, quatro abas de navegação, selo de estado do daemon,
 * chip de uso de VRAM, controles de janela e colapso responsivo abaixo de 720 px.
 */
@Component({
  selector: 'app-top-nav-bar',
  standalone: true,
  imports: [IconComponent, StatusPillComponent, NotificationsMenuComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    class: 'block w-full shrink-0 relative z-30',
    '(document:keydown.escape)': 'onDocumentEscape()',
    '(document:click)': 'onDocumentClick($event)',
  },
  template: `
    <header
      data-testid="top-nav"
      class="relative min-h-14 w-full bg-[var(--lsm-surface)] border-b border-[var(--lsm-border-subtle)] text-[var(--lsm-ink-primary)] flex items-center select-none"
    >
      <!-- Marca (área arrastável) -->
      <div
        data-tauri-drag-region
        class="h-14 pl-3.5 pr-3 flex items-center gap-2.5 shrink-0 cursor-default"
      >
        <span
          class="w-7 h-7 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-primary)] text-[var(--lsm-on-primary)] flex items-center justify-center shrink-0 pointer-events-none"
          aria-hidden="true"
        >
          <lsm-icon name="terminal" [size]="16" />
        </span>
        <span
          class="text-sm font-semibold tracking-tight text-[var(--lsm-ink-primary)] whitespace-nowrap pointer-events-none"
        >
          Llama Manager
        </span>
      </div>

      <!-- Navegação em abas (>= 720 px) ou botão de menu (< 720 px) -->
      @if (!isCompact()) {
        <nav aria-label="Navegação principal" class="flex items-center shrink-0">
          <div role="tablist" aria-label="Seções do aplicativo" class="flex items-center gap-1">
            @for (item of navItems; track item.id; let idx = $index) {
              <button
                #tabBtn
                type="button"
                role="tab"
                [attr.data-testid]="'nav-' + item.id"
                [attr.aria-selected]="store.activeTab() === item.id"
                [attr.tabindex]="store.activeTab() === item.id ? 0 : -1"
                (click)="selectTab(item.id)"
                (keydown)="onTabKeydown($event, idx)"
                class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] border text-[13px] leading-none inline-flex items-center gap-1.5 whitespace-nowrap transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--lsm-primary)]"
                [class]="
                  store.activeTab() === item.id
                    ? 'bg-[var(--lsm-surface-subtle)] text-[var(--lsm-primary)] border-[var(--lsm-border-control)] font-semibold'
                    : 'bg-transparent text-[var(--lsm-ink-secondary)] border-transparent font-medium hover:bg-[var(--lsm-surface-subtle)] hover:text-[var(--lsm-ink-primary)]'
                "
              >
                <lsm-icon [name]="item.icon" [size]="17" />
                <span>{{ item.label }}</span>
                @if (item.id === 'shell' && store.activeInstancesCount() > 0) {
                  <span
                    class="font-mono-tabular text-[10px] font-semibold uppercase tracking-wide px-1.5 py-0.5 rounded-[var(--lsm-radius-chip)] bg-[color-mix(in_srgb,var(--lsm-status-active)_8%,var(--lsm-surface))] text-[var(--lsm-status-active)] border border-[color-mix(in_srgb,var(--lsm-status-active)_25%,var(--lsm-surface))]"
                  >
                    LIVE
                  </span>
                }
              </button>
            }
          </div>
        </nav>
      } @else {
        <nav aria-label="Navegação principal" class="flex items-center shrink-0">
          <button
            #menuToggleBtn
            type="button"
            data-testid="nav-menu-toggle"
            aria-haspopup="menu"
            [attr.aria-expanded]="compactMenuOpen()"
            [attr.aria-controls]="compactMenuOpen() ? 'top-nav-compact-menu' : null"
            aria-label="Abrir menu de navegação"
            (click)="toggleCompactMenu()"
            class="min-h-[var(--lsm-control-height)] px-2.5 rounded-[var(--lsm-radius-control)] border border-[var(--lsm-border-control)] bg-[var(--lsm-surface-subtle)] text-[var(--lsm-ink-primary)] hover:bg-[var(--lsm-surface-hover)] text-[13px] font-medium inline-flex items-center gap-1.5 whitespace-nowrap transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--lsm-primary)]"
          >
            <lsm-icon [name]="compactMenuOpen() ? 'close' : 'menu'" [size]="18" />
            <span>{{ activeTabLabel() }}</span>
          </button>
        </nav>
      }

      <!-- Área livre arrastável -->
      <div data-tauri-drag-region class="flex-1 h-14 min-w-2 cursor-default"></div>

      <!-- Status e telemetria rápida -->
      <div class="flex items-center gap-2 pr-2 shrink-0">
        <app-notifications-menu />

        <lsm-status-pill data-testid="daemon-badge" [label]="daemonLabel()" [tone]="daemonTone()" />

        <span
          data-testid="vram-chip"
          [attr.aria-label]="vramAriaLabel()"
          class="font-mono-tabular inline-flex items-center gap-1.5 px-2.5 py-1 rounded-[var(--lsm-radius-chip)] bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-chip)] text-xs font-medium text-[var(--lsm-ink-tertiary)] leading-none whitespace-nowrap"
        >
          <lsm-icon name="memory" [size]="14" />
          <span>{{ vramChipLabel() }}</span>
        </span>
      </div>

      <!-- Controles de janela -->
      <div
        class="flex items-center h-14 border-l border-[var(--lsm-border-subtle)] shrink-0"
        role="group"
        aria-label="Controles da janela"
      >
        <button
          type="button"
          data-testid="btn-window-minimize"
          aria-label="Minimizar"
          title="Minimizar"
          (click)="api.minimizeWindow()"
          class="h-full min-h-[var(--lsm-control-height)] inline-flex items-center justify-center text-[var(--lsm-ink-secondary)] hover:bg-[var(--lsm-surface-subtle)] hover:text-[var(--lsm-ink-primary)] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-[var(--lsm-primary)]"
          [class]="isCompact() ? 'w-9' : 'w-11'"
        >
          <lsm-icon name="minimize" [size]="16" />
        </button>
        <button
          type="button"
          data-testid="btn-window-maximize"
          aria-label="Maximizar"
          title="Maximizar"
          (click)="api.toggleMaximizeWindow()"
          class="h-full min-h-[var(--lsm-control-height)] inline-flex items-center justify-center text-[var(--lsm-ink-secondary)] hover:bg-[var(--lsm-surface-subtle)] hover:text-[var(--lsm-ink-primary)] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-[var(--lsm-primary)]"
          [class]="isCompact() ? 'w-9' : 'w-11'"
        >
          <lsm-icon name="crop_square" [size]="15" />
        </button>
        <button
          type="button"
          data-testid="btn-window-close"
          aria-label="Fechar"
          title="Fechar"
          (click)="api.closeWindow()"
          class="h-full min-h-[var(--lsm-control-height)] inline-flex items-center justify-center text-[var(--lsm-ink-secondary)] hover:bg-[var(--lsm-status-error-bg)] hover:text-[var(--lsm-status-error)] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-[var(--lsm-status-error)]"
          [class]="isCompact() ? 'w-9' : 'w-11'"
        >
          <lsm-icon name="close" [size]="16" />
        </button>
      </div>

      <!-- Menu suspenso responsivo (< 720 px) -->
      @if (isCompact() && compactMenuOpen()) {
        <div
          id="top-nav-compact-menu"
          role="menu"
          aria-label="Seções do aplicativo"
          class="absolute left-3 top-[calc(100%+4px)] z-50 min-w-56 p-1.5 rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] flex flex-col gap-1"
        >
          @for (item of navItems; track item.id; let idx = $index) {
            <button
              #menuItemBtn
              type="button"
              role="menuitem"
              [attr.data-testid]="'nav-' + item.id"
              [attr.aria-current]="store.activeTab() === item.id ? 'page' : null"
              (click)="selectTab(item.id)"
              (keydown)="onMenuKeydown($event, idx)"
              class="w-full min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] border text-[13px] text-left flex items-center justify-between gap-2 transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--lsm-primary)]"
              [class]="
                store.activeTab() === item.id
                  ? 'bg-[var(--lsm-surface-subtle)] text-[var(--lsm-primary)] border-[var(--lsm-border-control)] font-semibold'
                  : 'bg-transparent text-[var(--lsm-ink-secondary)] border-transparent font-medium hover:bg-[var(--lsm-surface-subtle)] hover:text-[var(--lsm-ink-primary)]'
              "
            >
              <span class="inline-flex items-center gap-2">
                <lsm-icon [name]="item.icon" [size]="17" />
                <span>{{ item.label }}</span>
              </span>
              @if (item.id === 'shell' && store.activeInstancesCount() > 0) {
                <span
                  class="font-mono-tabular text-[10px] font-semibold uppercase tracking-wide px-1.5 py-0.5 rounded-[var(--lsm-radius-chip)] bg-[color-mix(in_srgb,var(--lsm-status-active)_8%,var(--lsm-surface))] text-[var(--lsm-status-active)] border border-[color-mix(in_srgb,var(--lsm-status-active)_25%,var(--lsm-surface))]"
                >
                  LIVE
                </span>
              }
            </button>
          }
        </div>
      }
    </header>
  `,
})
export class TopNavBarComponent {
  readonly store = inject(InstancesStore);
  readonly api = inject(TauriClientService);
  private readonly hostRef = inject(ElementRef<HTMLElement>);
  private readonly destroyRef = inject(DestroyRef);

  private readonly tabButtons = viewChildren<ElementRef<HTMLButtonElement>>('tabBtn');
  private readonly menuItemButtons = viewChildren<ElementRef<HTMLButtonElement>>('menuItemBtn');
  private readonly menuToggleButton = viewChild<ElementRef<HTMLButtonElement>>('menuToggleBtn');

  readonly navItems: readonly NavItem[] = [
    { id: 'instances', label: 'Instâncias', icon: 'layers' },
    { id: 'profiles', label: 'Perfis', icon: 'tune' },
    { id: 'shell', label: 'Logs', icon: 'terminal' },
    { id: 'settings', label: 'Configurações', icon: 'settings' },
  ];

  readonly isCompact = signal<boolean>(false);
  readonly compactMenuOpen = signal<boolean>(false);

  readonly activeTabLabel = computed(() => {
    const active = this.store.activeTab();
    return this.navItems.find((item) => item.id === active)?.label ?? 'Menu';
  });

  readonly daemonLabel = computed(() =>
    this.store.activeInstancesCount() > 0 ? 'DAEMON ATIVO' : 'PRONTO',
  );

  readonly daemonTone = computed<StatusPillTone>(() =>
    this.store.activeInstancesCount() > 0 ? 'active' : 'neutral',
  );

  readonly vramChipLabel = computed(() => {
    const vram = this.store.vramStatus()?.vram;
    if (!vram || vram.total_bytes <= 0) {
      return 'VRAM --';
    }
    const used = (vram.used_bytes / BYTES_PER_GIB).toFixed(1).replace('.', ',');
    const total = (vram.total_bytes / BYTES_PER_GIB).toFixed(1).replace('.', ',');
    return `VRAM ${used} / ${total} GB`;
  });

  readonly vramAriaLabel = computed(() => {
    const vram = this.store.vramStatus()?.vram;
    if (!vram || vram.total_bytes <= 0) {
      return 'Leitura de VRAM indisponível';
    }
    const used = (vram.used_bytes / BYTES_PER_GIB).toFixed(1).replace('.', ',');
    const total = (vram.total_bytes / BYTES_PER_GIB).toFixed(1).replace('.', ',');
    return `Uso de VRAM: ${used} de ${total} GB`;
  });

  constructor() {
    afterNextRender(() => {
      const hostEl = this.hostRef.nativeElement;
      const updateWidth = (width: number) => {
        const nextCompact = width > 0 && width < COMPACT_BREAKPOINT_PX;
        this.isCompact.set(nextCompact);
        if (!nextCompact && this.compactMenuOpen()) {
          this.compactMenuOpen.set(false);
        }
      };

      updateWidth(hostEl.getBoundingClientRect().width);

      if (typeof ResizeObserver !== 'undefined') {
        const observer = new ResizeObserver((entries) => {
          const entry = entries[0];
          if (entry) {
            updateWidth(entry.contentRect.width);
          }
        });
        observer.observe(hostEl);
        this.destroyRef.onDestroy(() => observer.disconnect());
      }
    });
  }

  selectTab(tab: NavTab): void {
    this.store.activeTab.set(tab);
    this.compactMenuOpen.set(false);
  }

  toggleCompactMenu(): void {
    const next = !this.compactMenuOpen();
    this.compactMenuOpen.set(next);
    if (next) {
      queueMicrotask(() => {
        const activeIdx = this.navItems.findIndex((item) => item.id === this.store.activeTab());
        const target = this.menuItemButtons()[activeIdx >= 0 ? activeIdx : 0];
        target?.nativeElement.focus();
      });
    }
  }

  onTabKeydown(event: KeyboardEvent, currentIndex: number): void {
    const count = this.navItems.length;
    let nextIndex: number | null = null;

    switch (event.key) {
      case 'ArrowRight':
      case 'ArrowDown':
        nextIndex = (currentIndex + 1) % count;
        break;
      case 'ArrowLeft':
      case 'ArrowUp':
        nextIndex = (currentIndex - 1 + count) % count;
        break;
      case 'Home':
        nextIndex = 0;
        break;
      case 'End':
        nextIndex = count - 1;
        break;
      default:
        return;
    }

    event.preventDefault();
    const nextItem = this.navItems[nextIndex];
    if (nextItem) {
      this.store.activeTab.set(nextItem.id);
      this.tabButtons()[nextIndex]?.nativeElement.focus();
    }
  }

  onMenuKeydown(event: KeyboardEvent, currentIndex: number): void {
    const buttons = this.menuItemButtons();
    const count = buttons.length;
    if (count === 0) return;

    let nextIndex: number | null = null;
    switch (event.key) {
      case 'ArrowDown':
        nextIndex = (currentIndex + 1) % count;
        break;
      case 'ArrowUp':
        nextIndex = (currentIndex - 1 + count) % count;
        break;
      case 'Home':
        nextIndex = 0;
        break;
      case 'End':
        nextIndex = count - 1;
        break;
      case 'Escape':
        event.preventDefault();
        this.closeCompactMenuAndFocusToggle();
        return;
      default:
        return;
    }

    event.preventDefault();
    buttons[nextIndex]?.nativeElement.focus();
  }

  protected onDocumentEscape(): void {
    if (this.compactMenuOpen()) {
      this.closeCompactMenuAndFocusToggle();
    }
  }

  protected onDocumentClick(event: MouseEvent): void {
    if (!this.compactMenuOpen()) return;
    const target = event.target;
    if (target instanceof Node && !this.hostRef.nativeElement.contains(target)) {
      this.compactMenuOpen.set(false);
    }
  }

  private closeCompactMenuAndFocusToggle(): void {
    this.compactMenuOpen.set(false);
    this.menuToggleButton()?.nativeElement.focus();
  }
}
