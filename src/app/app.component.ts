import { Component, inject, OnInit } from '@angular/core';
import { CloseConfirmModalComponent } from './components/close-confirm-modal.component';
import { InstancePanelComponent } from './components/instance-panel.component';
import { NavSidebarComponent } from './components/nav-sidebar.component';
import { OrphanRecoveryModalComponent } from './components/orphan-recovery-modal.component';
import { ProfilesViewComponent } from './components/profiles-view.component';
import { SettingsViewComponent } from './components/settings-view.component';
import { ShellViewComponent } from './components/shell-view.component';
import { InstancesStore } from './services/instances.store';
import { TauriClientService } from './services/tauri-client.service';

@Component({
  selector: 'app-root',
  standalone: true,
  imports: [
    NavSidebarComponent,
    InstancePanelComponent,
    ProfilesViewComponent,
    ShellViewComponent,
    SettingsViewComponent,
    CloseConfirmModalComponent,
    OrphanRecoveryModalComponent,
  ],
  template: `
    <div class="h-screen w-screen flex flex-col bg-[#0b1326] text-[#dae2fd] overflow-hidden">
      <!-- Custom Fluent Telemetry Titlebar -->
      <header
        class="h-10 shrink-0 bg-[#060e20]/90 border-b border-white/10 flex items-center justify-between select-none"
      >
        <div
          class="flex-1 h-full flex items-center px-3 gap-2.5 cursor-default"
          data-tauri-drag-region
        >
          <span
            class="w-5 h-5 rounded bg-[#38bdf8] text-[#00354a] font-mono-tabular text-[11px] font-bold flex items-center justify-center"
          >
            &gt;_
          </span>
          <span class="text-xs font-semibold tracking-wide text-[#dae2fd]">
            Llama Server Manager
          </span>
          <span
            class="font-mono-tabular text-[10px] px-2 py-0.5 rounded-full bg-[#222a3d] text-[#56e5a9] flex items-center gap-1.5"
          >
            <span class="w-1.5 h-1.5 rounded-full bg-[#56e5a9]"></span>
            {{ store.activeInstancesCount() > 0 ? 'DAEMON ATIVO' : 'PRONTO' }}
          </span>
        </div>

        <div class="flex items-center h-full">
          <button
            type="button"
            aria-label="Minimizar"
            (click)="api.minimizeWindow()"
            class="h-full w-11 flex items-center justify-center text-[#bdc8d1] hover:bg-[#222a3d] hover:text-[#dae2fd] text-xs cursor-pointer"
          >
            —
          </button>
          <button
            type="button"
            aria-label="Maximizar"
            (click)="api.toggleMaximizeWindow()"
            class="h-full w-11 flex items-center justify-center text-[#bdc8d1] hover:bg-[#222a3d] hover:text-[#dae2fd] text-xs cursor-pointer"
          >
            □
          </button>
          <button
            type="button"
            aria-label="Fechar"
            (click)="api.closeWindow()"
            class="h-full w-11 flex items-center justify-center text-[#bdc8d1] hover:bg-[#93000a] hover:text-[#ffdad6] text-xs cursor-pointer"
          >
            ✕
          </button>
        </div>
      </header>

      <!-- Main Body -->
      <div class="flex-1 flex min-h-0">
        <app-nav-sidebar />

        <main class="flex-1 overflow-y-auto p-5 bg-[#0b1326]">
          @if (store.buildInfo()?.config_warning; as warn) {
            <div class="mb-4 p-3 rounded-xl bg-[#f59e0b]/15 border border-[#f59e0b]/40 text-xs text-[#fcd34d]">
              {{ warn }}
            </div>
          }

          @switch (store.activeTab()) {
            @case ('instances') {
              <app-instance-panel />
            }
            @case ('profiles') {
              <app-profiles-view />
            }
            @case ('shell') {
              <app-shell-view />
            }
            @case ('settings') {
              <app-settings-view />
            }
          }
        </main>
      </div>

      <!-- Toast Feedback -->
      @if (store.toastMessage(); as toast) {
        <div
          class="fixed bottom-4 right-4 z-50 px-4 py-2.5 rounded-xl bg-[#222a3d] border border-[#38bdf8]/40 text-xs text-[#dae2fd] shadow-2xl"
        >
          {{ toast }}
        </div>
      }

      <app-close-confirm-modal />
      <app-orphan-recovery-modal />
    </div>
  `,
})
export class App implements OnInit {
  readonly store = inject(InstancesStore);
  readonly api = inject(TauriClientService);

  ngOnInit(): void {
    void this.store.init();
  }
}
