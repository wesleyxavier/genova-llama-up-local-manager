import { Component, computed, inject } from '@angular/core';
import { InstancesStore, NavTab } from '../services/instances.store';

@Component({
  selector: 'app-nav-sidebar',
  standalone: true,
  template: `
    <aside
      class="w-60 shrink-0 h-full bg-[#131b2e]/80 backdrop-blur-2xl border-r border-white/10 flex flex-col justify-between p-3 select-none"
    >
      <div class="flex flex-col gap-3">
        <div class="px-2 pt-1 flex items-center justify-between">
          <span class="font-mono-tabular text-[10px] text-[#87929a] uppercase tracking-wider">
            Navegação
          </span>
          <span class="font-mono-tabular text-[10px] text-[#8ed5ff] bg-[#222a3d] px-1.5 py-0.5 rounded">
            LOCAL-FIRST
          </span>
        </div>

        <nav class="flex flex-col gap-1" aria-label="Navegação principal">
          @for (item of navItems; track item.id) {
            <button
              type="button"
              [attr.data-testid]="'nav-' + item.id"
              (click)="selectTab(item.id)"
              class="w-full flex items-center justify-between px-3 py-2 rounded-lg text-left text-[13px] transition-colors cursor-pointer"
              [class]="
                store.activeTab() === item.id
                  ? 'bg-[#222a3d] text-[#8ed5ff] font-semibold shadow-inner border border-white/10'
                  : 'text-[#bdc8d1] hover:bg-[#171f33] hover:text-[#dae2fd] border border-transparent'
              "
            >
              <span class="flex items-center gap-2.5">
                <span class="font-mono-tabular text-xs opacity-80">{{ item.glyph }}</span>
                <span>{{ item.label }}</span>
              </span>
              @if (item.id === 'shell' && store.activeInstancesCount() > 0) {
                <span
                  class="font-mono-tabular text-[10px] px-1.5 py-0.5 rounded-full bg-[#3131c0] text-[#b0b2ff] font-semibold"
                >
                  LIVE
                </span>
              }
            </button>
          }
        </nav>
      </div>

      <div class="flex flex-col gap-2">
        <div class="p-2.5 rounded-lg bg-[#171f33]/80 border border-white/10 flex flex-col gap-1.5">
          <div class="flex items-center justify-between">
            <span class="font-mono-tabular text-[10px] text-[#bdc8d1]">Status Cluster</span>
            <span class="font-mono-tabular text-[10px] text-[#56e5a9] font-semibold flex items-center gap-1">
              <span class="w-1.5 h-1.5 rounded-full bg-[#56e5a9]"></span>
              {{ store.activeInstancesCount() }} ativa(s)
            </span>
          </div>
          <div class="flex items-center gap-1.5 text-[#bdc8d1]">
            <span class="text-[#56e5a9] text-xs">●</span>
            <span class="font-mono-tabular text-[10px]">100% Offline / Sem Telemetria</span>
          </div>
        </div>

        <div class="flex items-center justify-between px-1.5 pt-0.5 font-mono-tabular text-[10px] text-[#87929a]">
          <span class="truncate max-w-[120px]">{{ gpuShortName() }}</span>
          <span>{{ vramCompactLabel() }}</span>
        </div>
      </div>
    </aside>
  `,
})
export class NavSidebarComponent {
  readonly store = inject(InstancesStore);

  readonly navItems: { id: NavTab; label: string; glyph: string }[] = [
    { id: 'instances', label: 'Instâncias', glyph: '▣' },
    { id: 'profiles', label: 'Perfis de Ativação', glyph: '⚙' },
    { id: 'shell', label: 'Terminal & Logs', glyph: '›_' },
    { id: 'settings', label: 'Configurações', glyph: '☰' },
  ];

  readonly gpuShortName = computed(() => {
    const vram = this.store.vramStatus()?.vram;
    if (!vram) return 'GPU indisponível';
    return vram.gpu_name.replace('NVIDIA GeForce ', '');
  });

  readonly vramCompactLabel = computed(() => {
    const vram = this.store.vramStatus()?.vram;
    if (!vram) return 'VRAM --';
    const usedGb = (vram.used_bytes / 1024 ** 3).toFixed(1);
    const totalGb = (vram.total_bytes / 1024 ** 3).toFixed(1);
    return `VRAM ${usedGb}/${totalGb}G`;
  });

  selectTab(tab: NavTab): void {
    this.store.activeTab.set(tab);
  }
}
