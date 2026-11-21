import { Component, effect, inject, input, output, signal, untracked } from '@angular/core';
import { InstancesStore } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import { CommandPreview, ProcessingMode, Profile, ProfileInput } from '../types/ipc';

@Component({
  selector: 'app-profile-editor-modal',
  standalone: true,
  template: `
    <div class="flex flex-col gap-4" data-testid="profile-editor">
      <!-- Binários e Modelos em Disco -->
      <section class="rounded-xl bg-[#131b2e] border border-white/10 p-4 flex flex-col gap-3">
        <div class="flex items-center justify-between">
          <h3 class="text-sm font-semibold text-[#dae2fd]">Binários & Modelos em Disco</h3>
          <span class="font-mono-tabular text-[10px] text-[#56e5a9]">CAMINHOS LOCAIS</span>
        </div>

        <div class="flex flex-col gap-1">
          <label class="text-xs text-[#bdc8d1]">Nome do Perfil</label>
          <input
            type="text"
            [value]="name()"
            (input)="name.set(asValue($event))"
            [readonly]="isDefaultProfile()"
            data-testid="input-profile-name"
            class="px-3 py-2 rounded-lg bg-[#060e20] border border-white/10 text-xs text-[#dae2fd] read-only:opacity-70"
          />
        </div>

        <div class="flex flex-col gap-1">
          <label class="text-xs text-[#bdc8d1]">Executável (llama-server.exe)</label>
          <div class="flex gap-2">
            <input
              type="text"
              [value]="executablePath()"
              (input)="executablePath.set(asValue($event)); refreshPreview()"
              data-testid="input-executable-path"
              placeholder="C:\\ai\\bin\\llama-server.exe"
              class="flex-1 px-3 py-2 rounded-lg bg-[#060e20] border border-white/10 font-mono-tabular text-xs text-[#dae2fd]"
            />
            <button
              type="button"
              (click)="browseExecutable()"
              class="px-3 py-2 rounded-lg bg-[#222a3d] hover:bg-[#31394d] text-xs text-[#dae2fd] cursor-pointer"
            >
              Explorar...
            </button>
          </div>
        </div>

        <div class="flex flex-col gap-1">
          <label class="text-xs text-[#bdc8d1]">Arquivo de Modelo (.gguf)</label>
          <div class="flex gap-2">
            <input
              type="text"
              [value]="modelPath()"
              (input)="modelPath.set(asValue($event)); refreshPreview()"
              data-testid="input-model-path"
              placeholder="D:\\models\\modelo.gguf"
              class="flex-1 px-3 py-2 rounded-lg bg-[#060e20] border border-white/10 font-mono-tabular text-xs text-[#dae2fd]"
            />
            <button
              type="button"
              (click)="browseModel()"
              class="px-3 py-2 rounded-lg bg-[#222a3d] hover:bg-[#31394d] text-xs text-[#dae2fd] cursor-pointer"
            >
              Selecionar GGUF...
            </button>
          </div>
        </div>
      </section>

      <!-- Modo de Processamento Exclusivo (FR-012a) & Parâmetros -->
      <section class="rounded-xl bg-[#131b2e] border border-white/10 p-4 flex flex-col gap-3">
        <div class="flex items-center justify-between">
          <h3 class="text-sm font-semibold text-[#dae2fd]">Modo de Processamento & Parâmetros</h3>
          <span class="font-mono-tabular text-[10px] text-[#8ed5ff]">SEM DIVISÃO PARCIAL GPU+CPU</span>
        </div>

        <!-- Binary Exclusive Mode Selector (Constitution Principle I) -->
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
          <button
            type="button"
            data-testid="mode-gpu"
            (click)="setMode('gpu')"
            class="p-3 rounded-lg border text-left transition-all cursor-pointer"
            [class]="
              processingMode() === 'gpu'
                ? 'bg-[#222a3d] border-[#38bdf8] text-[#dae2fd]'
                : 'bg-[#060e20]/60 border-white/10 text-[#bdc8d1]'
            "
          >
            <div class="flex items-center justify-between">
              <span class="text-xs font-semibold">GPU (Modelo Inteiro na GPU)</span>
              <span class="font-mono-tabular text-[10px] text-[#56e5a9]">-ngl 999</span>
            </div>
            <p class="text-[11px] text-[#87929a] mt-1">
              Desempenho máximo; protegido pela trava de VRAM (≥ 2 GB livres para contexto).
            </p>
          </button>

          <button
            type="button"
            data-testid="mode-cpu"
            (click)="setMode('cpu_only')"
            class="p-3 rounded-lg border text-left transition-all cursor-pointer"
            [class]="
              processingMode() === 'cpu_only'
                ? 'bg-[#222a3d] border-[#c0c1ff] text-[#dae2fd]'
                : 'bg-[#060e20]/60 border-white/10 text-[#bdc8d1]'
            "
          >
            <div class="flex items-center justify-between">
              <span class="text-xs font-semibold">Somente CPU (Especial)</span>
              <span class="font-mono-tabular text-[10px] text-[#c0c1ff]">-ngl 0</span>
            </div>
            <p class="text-[11px] text-[#87929a] mt-1">
              Execução integral em RAM/CPU sem uso da GPU e sem trava de VRAM.
            </p>
          </button>
        </div>

        <div class="grid grid-cols-2 lg:grid-cols-4 gap-3">
          <div class="flex flex-col gap-1">
            <label class="text-[11px] text-[#bdc8d1]">Contexto (-c)</label>
            <input
              type="number"
              min="128"
              step="512"
              [value]="contextSize()"
              (input)="contextSize.set(asNumber($event, 4096)); refreshPreview()"
              data-testid="input-context-size"
              class="px-2.5 py-1.5 rounded-lg bg-[#060e20] border border-white/10 font-mono-tabular text-xs text-[#dae2fd]"
            />
          </div>

          <div class="flex flex-col gap-1">
            <label class="text-[11px] text-[#bdc8d1]">Threads (-t, opcional)</label>
            <input
              type="number"
              min="1"
              [value]="threadsInput() ?? ''"
              (input)="threadsInput.set(asOptionalNumber($event)); refreshPreview()"
              placeholder="Auto"
              class="px-2.5 py-1.5 rounded-lg bg-[#060e20] border border-white/10 font-mono-tabular text-xs text-[#dae2fd]"
            />
          </div>

          <div class="flex flex-col gap-1">
            <label class="text-[11px] text-[#bdc8d1]">Host (--host)</label>
            <input
              type="text"
              [value]="host()"
              (input)="onHostChanged(asValue($event))"
              data-testid="input-host"
              class="px-2.5 py-1.5 rounded-lg bg-[#060e20] border border-white/10 font-mono-tabular text-xs text-[#dae2fd]"
            />
          </div>

          <div class="flex flex-col gap-1">
            <label class="text-[11px] text-[#bdc8d1]">Porta (--port)</label>
            <input
              type="number"
              min="1024"
              max="65535"
              [value]="port()"
              (input)="port.set(asNumber($event, 8080)); refreshPreview()"
              data-testid="input-port"
              class="px-2.5 py-1.5 rounded-lg bg-[#060e20] border border-white/10 font-mono-tabular text-xs text-[#dae2fd]"
            />
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-3 pt-1">
          <label class="inline-flex items-center gap-2 text-xs text-[#dae2fd] cursor-pointer">
            <input
              type="checkbox"
              [checked]="flashAttention()"
              (change)="flashAttention.set(asChecked($event)); refreshPreview()"
              class="accent-[#38bdf8]"
            />
            Flash Attention (<span class="font-mono-tabular text-[#8ed5ff]">--flash-attn on</span>)
          </label>

          @if (isExternalHost()) {
            <label class="inline-flex items-center gap-2 text-xs text-[#ffb4ab] cursor-pointer">
              <input
                type="checkbox"
                [checked]="allowNetworkExposure()"
                (change)="allowNetworkExposure.set(asChecked($event))"
                class="accent-[#ef4444]"
              />
              Confirmo expor este servidor na rede fora de 127.0.0.1 (risco de acesso externo)
            </label>
          }
        </div>

        <div class="flex flex-col gap-1">
          <label class="text-[11px] text-[#bdc8d1]">
            Argumentos Adicionais (separados por espaço; -ngl/-m/-c/--host/--port são reservados)
          </label>
          <input
            type="text"
            [value]="extraArgsText()"
            (input)="extraArgsText.set(asValue($event)); refreshPreview()"
            placeholder="--embedding --temp 0.2"
            class="px-3 py-1.5 rounded-lg bg-[#060e20] border border-white/10 font-mono-tabular text-xs text-[#dae2fd]"
          />
        </div>
      </section>

      <!-- Command Preview -->
      <section class="rounded-xl bg-[#090d16] border border-white/10 p-3.5 flex flex-col gap-1.5">
        <div class="flex items-center justify-between font-mono-tabular text-[10px]">
          <span class="text-[#56e5a9]">PREVISÃO DA LINHA DE COMANDO EXECUTADA</span>
          <span class="text-[#87929a]">EXECUTADO COMO VETOR DE ARGUMENTOS (SEM SHELL)</span>
        </div>
        <code
          data-testid="command-preview-text"
          class="font-mono-tabular text-xs text-[#8ed5ff] break-all select-all"
        >
          {{ preview()?.display_line ?? '' }}
        </code>
      </section>

      @if (store.actionError(); as err) {
        <div class="p-3 rounded-lg bg-[#93000a]/40 border border-[#ffb4ab]/40 text-xs text-[#ffdad6]">
          <strong>{{ err.field ?? err.code }}:</strong> {{ err.message }}
        </div>
      }

      <!-- Action Footer -->
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          @if (isDefaultProfile()) {
            <button
              type="button"
              (click)="store.restoreDefaultProfile()"
              class="px-3 py-2 rounded-lg bg-[#171f33] hover:bg-[#222a3d] border border-white/10 text-xs text-[#bdc8d1] cursor-pointer"
            >
              ↺ Restaurar Padrão de Fábrica
            </button>
          } @else if (profile()?.id && !isCreating()) {
            <button
              type="button"
              (click)="deleteCurrent()"
              class="px-3 py-2 rounded-lg bg-[#93000a]/40 hover:bg-[#93000a]/80 text-xs text-[#ffb4ab] cursor-pointer"
            >
              Excluir Perfil
            </button>
          }
          @if (profile()?.id && !isCreating()) {
            <button
              type="button"
              (click)="duplicateCurrent()"
              class="px-3 py-2 rounded-lg bg-[#222a3d] hover:bg-[#31394d] text-xs text-[#dae2fd] cursor-pointer"
            >
              Duplicar Perfil
            </button>
          }
        </div>

        <div class="flex items-center gap-2">
          <button
            type="button"
            data-testid="btn-save-profile"
            (click)="saveOnly()"
            class="px-4 py-2 rounded-lg bg-[#222a3d] hover:bg-[#31394d] text-xs font-semibold text-[#dae2fd] cursor-pointer"
          >
            Salvar Alterações
          </button>
          <button
            type="button"
            data-testid="btn-save-and-start"
            (click)="saveAndStart()"
            class="px-4 py-2 rounded-lg bg-[#38bdf8] hover:bg-[#7bd0ff] text-xs font-semibold text-[#00354a] cursor-pointer"
          >
            ▶ Salvar e Ativar Agora
          </button>
        </div>
      </div>
    </div>
  `,
})
export class ProfileEditorModalComponent {
  readonly store = inject(InstancesStore);
  private readonly api = inject(TauriClientService);

  readonly profile = input<Profile | null>(null);
  readonly isCreating = input<boolean>(false);
  readonly createdOrSaved = output<Profile>();

  readonly name = signal('');
  readonly executablePath = signal('');
  readonly modelPath = signal('');
  readonly processingMode = signal<ProcessingMode>('gpu');
  readonly contextSize = signal(4096);
  readonly threadsInput = signal<number | null>(null);
  readonly flashAttention = signal(false);
  readonly host = signal('127.0.0.1');
  readonly allowNetworkExposure = signal(false);
  readonly port = signal(8080);
  readonly extraArgsText = signal('');

  readonly preview = signal<CommandPreview | null>(null);
  private lastLoadedKey: string | null = null;

  constructor() {
    effect(() => {
      const creating = this.isCreating();
      const p = this.profile();
      const key = creating ? '__creating__' : `${p?.id ?? 'none'}:${p?.updated_at_utc ?? ''}`;
      if (key === this.lastLoadedKey) {
        return;
      }
      this.lastLoadedKey = key;

      untracked(() => {
        if (creating || !p) {
          this.name.set('Novo Perfil');
          this.executablePath.set(this.store.profiles()[0]?.executable_path ?? '');
          this.modelPath.set('');
          this.processingMode.set('gpu');
          this.contextSize.set(4096);
          this.threadsInput.set(null);
          this.flashAttention.set(false);
          this.host.set('127.0.0.1');
          this.allowNetworkExposure.set(false);
          this.port.set(this.nextFreePort());
          this.extraArgsText.set('');
        } else {
          this.name.set(p.name);
          this.executablePath.set(p.executable_path);
          this.modelPath.set(p.model_path);
          this.processingMode.set(p.processing_mode);
          this.contextSize.set(p.context_size);
          this.threadsInput.set(p.threads);
          this.flashAttention.set(p.flash_attention);
          this.host.set(p.host);
          this.allowNetworkExposure.set(p.allow_network_exposure);
          this.port.set(p.port);
          this.extraArgsText.set(p.extra_args.join(' '));
        }
        void this.refreshPreview();
      });
    });
  }

  asValue(ev: Event): string {
    return (ev.target as HTMLInputElement).value;
  }

  asNumber(ev: Event, fallback: number): number {
    const parsed = Number((ev.target as HTMLInputElement).value);
    return Number.isFinite(parsed) ? parsed : fallback;
  }

  asOptionalNumber(ev: Event): number | null {
    const raw = (ev.target as HTMLInputElement).value.trim();
    if (raw === '') return null;
    const parsed = Number(raw);
    return Number.isFinite(parsed) ? parsed : null;
  }

  asChecked(ev: Event): boolean {
    return (ev.target as HTMLInputElement).checked;
  }

  isDefaultProfile(): boolean {
    return !this.isCreating() && Boolean(this.profile()?.is_default);
  }

  isExternalHost(): boolean {
    const h = this.host().trim().toLowerCase();
    return h !== '' && h !== '127.0.0.1' && h !== 'localhost' && h !== '::1';
  }

  onHostChanged(val: string): void {
    this.host.set(val);
    if (!this.isExternalHost()) {
      this.allowNetworkExposure.set(false);
    }
    void this.refreshPreview();
  }

  setMode(mode: ProcessingMode): void {
    this.processingMode.set(mode);
    void this.refreshPreview();
  }

  private buildInput(): ProfileInput {
    const extra_args = this.extraArgsText()
      .split(/\s+/)
      .map((s) => s.trim())
      .filter((s) => s.length > 0);
    return {
      name: this.name(),
      processing_mode: this.processingMode(),
      executable_path: this.executablePath(),
      model_path: this.modelPath(),
      context_size: this.contextSize(),
      threads: this.threadsInput(),
      flash_attention: this.flashAttention(),
      host: this.host(),
      allow_network_exposure: this.allowNetworkExposure(),
      port: this.port(),
      extra_args,
    };
  }

  async refreshPreview(): Promise<void> {
    try {
      const p = await this.api.previewProfileCommand(this.buildInput());
      this.preview.set(p);
    } catch {
      // Ignore transient preview errors while typing
    }
  }

  async browseExecutable(): Promise<void> {
    const picked = await this.api.pickFile(
      'Selecionar llama-server.exe',
      ['exe'],
      'Executável Windows',
    );
    if (picked) {
      this.executablePath.set(picked);
      void this.refreshPreview();
    }
  }

  async browseModel(): Promise<void> {
    const picked = await this.api.pickFile('Selecionar Modelo GGUF', ['gguf'], 'Modelos GGUF');
    if (picked) {
      this.modelPath.set(picked);
      void this.refreshPreview();
    }
  }

  async saveOnly(): Promise<Profile | null> {
    const id = this.isCreating() ? null : (this.profile()?.id ?? null);
    const saved = await this.store.saveProfile(id, this.buildInput());
    if (saved) {
      this.createdOrSaved.emit(saved);
    }
    return saved;
  }

  async saveAndStart(): Promise<void> {
    const saved = await this.saveOnly();
    if (saved) {
      await this.store.startInstance(saved.id);
      this.store.activeTab.set('instances');
    }
  }

  async duplicateCurrent(): Promise<void> {
    const p = this.profile();
    if (!p) return;
    await this.store.duplicateProfile(p.id, `${p.name} (Cópia)`, this.nextFreePort());
  }

  async deleteCurrent(): Promise<void> {
    const p = this.profile();
    if (!p) return;
    await this.store.deleteProfile(p.id);
  }

  private nextFreePort(): number {
    const used = new Set(this.store.profiles().map((p) => p.port));
    let candidate = 8080;
    while (used.has(candidate) && candidate < 65535) {
      candidate += 1;
    }
    return candidate;
  }
}
