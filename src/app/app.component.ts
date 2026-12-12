import { Component, inject, OnInit } from '@angular/core';
import { CloseConfirmModalComponent } from './components/close-confirm-modal.component';
import { InstancePanelComponent } from './components/instance-panel.component';
import { OrphanRecoveryModalComponent } from './components/orphan-recovery-modal.component';
import { ProfilesViewComponent } from './components/profiles-view.component';
import { SettingsViewComponent } from './components/settings-view.component';
import { ShellViewComponent } from './components/shell-view.component';
import { TopNavBarComponent } from './components/top-nav-bar.component';
import { InstancesStore } from './services/instances.store';

@Component({
  selector: 'app-root',
  standalone: true,
  imports: [
    TopNavBarComponent,
    InstancePanelComponent,
    ProfilesViewComponent,
    ShellViewComponent,
    SettingsViewComponent,
    CloseConfirmModalComponent,
    OrphanRecoveryModalComponent,
  ],
  template: `
    <div
      class="h-screen w-screen flex flex-col bg-[var(--lsm-bg)] text-[var(--lsm-ink-primary)] overflow-hidden"
    >
      <app-top-nav-bar />

      <!-- Main Body -->
      <main class="flex-1 min-h-0 overflow-y-auto p-5 bg-[var(--lsm-bg)]">
        @if (store.buildInfo()?.config_warning; as warn) {
          <div
            role="alert"
            class="mb-4 p-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-status-warn-bg)] border border-[var(--lsm-status-warn-border)] text-xs text-[var(--lsm-status-warn)]"
          >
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

      <!-- Toast Feedback -->
      @if (store.toastMessage(); as toast) {
        <div
          role="status"
          aria-live="polite"
          class="fixed bottom-4 right-4 z-50 px-4 py-2.5 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] text-xs font-medium text-[var(--lsm-ink-primary)] shadow-[var(--lsm-shadow-card)]"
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

  ngOnInit(): void {
    void this.store.init();
  }
}
