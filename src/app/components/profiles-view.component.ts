import { Component, computed, inject, signal } from '@angular/core';
import { InstancesStore } from '../services/instances.store';
import { Profile } from '../types/ipc';
import { ProfileEditorModalComponent } from './profile-editor-modal.component';

@Component({
  selector: 'app-profiles-view',
  standalone: true,
  imports: [ProfileEditorModalComponent],
  template: `
    <div class="flex flex-col gap-5" data-testid="profiles-view">
      <div class="flex flex-col md:flex-row md:items-center justify-between gap-3">
        <div>
          <h1 class="text-2xl font-semibold text-[#dae2fd] tracking-tight">
            Perfis de Ativação
          </h1>
          <p class="text-xs text-[#bdc8d1]">
            Configure o perfil padrão e perfis customizados com argumentos gerenciados e validação pré-voo.
          </p>
        </div>

        <div class="flex items-center gap-2">
          <button
            type="button"
            (click)="store.restoreDefaultProfile()"
            class="px-3 py-2 rounded-lg bg-[#171f33] hover:bg-[#222a3d] border border-white/10 text-xs text-[#bdc8d1] cursor-pointer"
          >
            ↺ Restaurar Perfil Padrão de Fábrica
          </button>
          <button
            type="button"
            data-testid="btn-new-profile"
            (click)="startCreate()"
            class="px-3.5 py-2 rounded-lg bg-[#38bdf8] hover:bg-[#7bd0ff] text-[#00354a] text-xs font-semibold cursor-pointer"
          >
            + Criar Novo Perfil
          </button>
        </div>
      </div>

      <div class="grid grid-cols-1 lg:grid-cols-12 gap-5 items-start">
        <!-- Left Profile List -->
        <div class="lg:col-span-4 flex flex-col gap-2.5">
          @for (p of store.profiles(); track p.id) {
            <button
              type="button"
              [attr.data-testid]="'profile-item-' + p.id"
              (click)="selectProfile(p.id)"
              class="w-full text-left p-3.5 rounded-xl border transition-colors cursor-pointer"
              [class]="
                !creatingNew() && store.selectedProfileId() === p.id
                  ? 'bg-[#222a3d] border-[#38bdf8]/60 shadow-md'
                  : 'bg-[#131b2e] border-white/10 hover:bg-[#171f33]'
              "
            >
              <div class="flex items-center justify-between gap-2">
                <span class="text-sm font-semibold text-[#dae2fd] truncate">{{ p.name }}</span>
                <span
                  class="font-mono-tabular text-[10px] px-1.5 py-0.5 rounded shrink-0"
                  [class]="
                    p.is_default
                      ? 'bg-[#38bdf8]/20 text-[#8ed5ff]'
                      : 'bg-[#171f33] text-[#bdc8d1]'
                  "
                >
                  {{ p.is_default ? 'Padrão' : 'Custom' }}
                </span>
              </div>
              <div class="mt-1.5 flex items-center justify-between font-mono-tabular text-[11px] text-[#87929a]">
                <span>port: {{ p.port }} • ctx: {{ p.context_size }}</span>
                <span [class]="p.processing_mode === 'cpu_only' ? 'text-[#c0c1ff]' : 'text-[#56e5a9]'">
                  {{ p.processing_mode === 'cpu_only' ? 'CPU' : 'GPU' }}
                </span>
              </div>
            </button>
          }

          <div class="p-3.5 rounded-xl bg-[#131b2e]/70 border border-white/10 text-[11px] text-[#bdc8d1] leading-relaxed">
            <strong class="text-[#8ed5ff]">Garantia de Isolamento:</strong> todo perfil é executado diretamente em
            <code class="font-mono-tabular text-[#56e5a9]">llama-server.exe</code> com vetor de argumentos sem
            concatenação em shell e sem scripts externos.
          </div>
        </div>

        <!-- Right Editor -->
        <div class="lg:col-span-8">
          <app-profile-editor-modal
            [profile]="selectedProfile()"
            [isCreating]="creatingNew()"
            (createdOrSaved)="onSaved($event)"
          />
        </div>
      </div>
    </div>
  `,
})
export class ProfilesViewComponent {
  readonly store = inject(InstancesStore);
  readonly creatingNew = signal<boolean>(false);

  readonly selectedProfile = computed<Profile | null>(() => {
    const id = this.store.selectedProfileId();
    return this.store.profiles().find((p) => p.id === id) ?? this.store.profiles()[0] ?? null;
  });

  selectProfile(id: string): void {
    this.creatingNew.set(false);
    this.store.actionError.set(null);
    this.store.selectedProfileId.set(id);
  }

  startCreate(): void {
    this.store.actionError.set(null);
    this.creatingNew.set(true);
  }

  onSaved(profile: Profile): void {
    this.creatingNew.set(false);
    this.store.selectedProfileId.set(profile.id);
  }
}
