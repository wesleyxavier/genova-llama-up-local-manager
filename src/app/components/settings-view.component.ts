import {
  ChangeDetectionStrategy,
  Component,
  computed,
  effect,
  inject,
  OnInit,
  signal,
} from '@angular/core';
import { FormsModule } from '@angular/forms';
import { InstancesStore } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import { AppSettings } from '../types/ipc';
import { ActionButtonComponent } from '../ui/action-button.component';

const BYTES_PER_MIB = 1024 * 1024;
const BYTES_PER_GIB = 1024 ** 3;
const DEFAULT_LOCAL_API_PORT = 11440;

@Component({
  selector: 'app-settings-view',
  standalone: true,
  imports: [FormsModule, ActionButtonComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div
      class="flex flex-col gap-5 max-w-[1216px] w-full mx-auto"
      data-testid="settings-view"
    >
      <!-- Cabeçalho -->
      <header class="flex flex-wrap items-center gap-4">
        <div class="flex flex-wrap items-baseline gap-x-4 gap-y-1 flex-1 min-w-0">
          <h1 class="m-0 text-[22px] font-semibold tracking-tight text-[var(--lsm-ink-primary)]">
            Configurações
          </h1>
          <p class="m-0 text-[13px] text-[var(--lsm-ink-secondary)]">
            Nada é gravado até você salvar.
          </p>
        </div>

        <lsm-action-button
          variant="primary"
          icon="save"
          testId="btn-save-settings"
          [disabled]="saving()"
          (pressed)="save()"
        >
          {{ saving() ? 'Salvando...' : 'Salvar alterações' }}
        </lsm-action-button>
      </header>

      @if (store.actionError(); as err) {
        <div
          role="alert"
          class="px-4 py-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-status-error-bg)] border border-[var(--lsm-status-error-border)] text-[13px] text-[var(--lsm-status-error)]"
        >
          {{ err.message }}
        </div>
      }

      <!-- Layout 2 colunas (empilha em < 1024px / 720px) -->
      <div class="grid grid-cols-1 lg:grid-cols-[minmax(0,1fr)_340px] gap-5 items-start">
        <!-- Coluna Esquerda -->
        <div class="flex flex-col gap-4 min-w-0">
          <!-- Executável do llama-server -->
          <section
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-3.5"
          >
            <h2 class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]">
              Executável do llama-server
            </h2>

            <div class="flex flex-col gap-1.5">
              <label
                for="settings-global-executable"
                class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
              >
                Caminho global, usado por todos os perfis sem sobrescrita
              </label>
              <div class="flex flex-col sm:flex-row gap-2">
                <input
                  id="settings-global-executable"
                  type="text"
                  [(ngModel)]="globalExecutablePath"
                  data-testid="input-global-executable"
                  placeholder="C:\\llama.cpp\\build\\bin\\Release\\llama-server.exe"
                  class="flex-1 min-w-0 min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)] placeholder:text-[var(--lsm-ink-secondary)]"
                />
                <lsm-action-button
                  variant="secondary"
                  icon="folder_open"
                  testId="btn-browse-executable"
                  (pressed)="browseExecutable()"
                >
                  Explorar
                </lsm-action-button>
              </div>
            </div>

            <p class="m-0 text-[12px] text-[var(--lsm-ink-secondary)]">
              Um perfil pode usar outro executável no campo Arquivos do editor.
            </p>
          </section>

          <!-- Janela e inicialização -->
          <section
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-3.5"
          >
            <h2 class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]">
              Janela e inicialização
            </h2>

            <label
              class="flex items-start gap-3 p-2.5 rounded-[var(--lsm-radius-control)] hover:bg-[var(--lsm-surface-subtle)] transition-colors cursor-pointer"
            >
              <input
                type="checkbox"
                [(ngModel)]="minimizeToTray"
                data-testid="toggle-minimize-tray"
                class="mt-0.5 w-4 h-4 shrink-0 accent-[var(--lsm-primary)] cursor-pointer"
              />
              <span class="flex flex-col gap-0.5">
                <span class="text-[13px] font-medium text-[var(--lsm-ink-primary)]">
                  Minimizar para a bandeja ao fechar
                </span>
                <span class="text-[12px] text-[var(--lsm-ink-secondary)]">
                  As instâncias ativas continuam rodando em segundo plano.
                </span>
              </span>
            </label>

            <label
              class="flex items-start gap-3 p-2.5 rounded-[var(--lsm-radius-control)] hover:bg-[var(--lsm-surface-subtle)] transition-colors cursor-pointer"
            >
              <input
                type="checkbox"
                [(ngModel)]="autostartEnabled"
                data-testid="toggle-autostart"
                class="mt-0.5 w-4 h-4 shrink-0 accent-[var(--lsm-primary)] cursor-pointer"
              />
              <span class="flex flex-col gap-0.5">
                <span class="text-[13px] font-medium text-[var(--lsm-ink-primary)]">
                  Iniciar com o Windows
                </span>
                <span class="text-[12px] text-[var(--lsm-ink-secondary)]">
                  Desligado por padrão. Perfis marcados como Iniciar com o app sobem junto.
                </span>
              </span>
            </label>
          </section>

          <!-- Memória e ciclo de vida -->
          <section
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-4"
          >
            <h2 class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]">
              Memória e ciclo de vida
            </h2>

            <div class="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
              <div class="flex flex-col gap-1.5">
                <label
                  for="settings-vram-reserve"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Reserva de VRAM livre (GB). É um aviso, não bloqueia
                </label>
                <input
                  id="settings-vram-reserve"
                  type="number"
                  min="2"
                  step="0.5"
                  [(ngModel)]="vramReserveGb"
                  data-testid="input-vram-reserve"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
                />
              </div>

              <div class="flex flex-col gap-1.5">
                <label
                  for="settings-vram-tolerance"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Tolerância descontada da reserva (MB)
                </label>
                <input
                  id="settings-vram-tolerance"
                  type="number"
                  min="0"
                  step="50"
                  [(ngModel)]="vramToleranceMb"
                  data-testid="input-vram-tolerance"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
                />
              </div>

              <div class="flex flex-col gap-1.5">
                <label
                  for="settings-startup-timeout"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Tempo limite de inicialização (15 a 600 s)
                </label>
                <input
                  id="settings-startup-timeout"
                  type="number"
                  min="15"
                  max="600"
                  [(ngModel)]="startupTimeoutSecs"
                  data-testid="input-startup-timeout"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
                />
              </div>
            </div>

            <div
              class="px-3 py-2.5 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-chip)] text-[13px] leading-relaxed text-[var(--lsm-ink-tertiary)]"
            >
              Encerrar Tudo e Sair tenta finalizar todos os processos e confirma o resultado. O que
              não for encerrado aparece como remanescente na próxima abertura.
            </div>
          </section>

          <!-- Dados e logs -->
          <section
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-4"
          >
            <h2 class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]">
              Dados e logs
            </h2>

            <div class="flex flex-col gap-1.5">
              <span class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]">
                Pasta de dados
              </span>
              <div class="flex flex-wrap items-center gap-2.5">
                <span
                  class="flex-1 min-w-[200px] break-all font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
                >
                  {{ store.buildInfo()?.data_dir ?? '%APPDATA%\\LlamaServerManager' }}
                </span>
                <lsm-action-button
                  variant="secondary"
                  icon="folder"
                  testId="btn-open-data-folder"
                  (pressed)="openFolder()"
                >
                  Abrir pasta
                </lsm-action-button>
              </div>
            </div>

            <div class="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
              <div class="flex flex-col gap-1.5">
                <label
                  for="settings-max-log-mb"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Tamanho máximo por log (MB, mínimo 1)
                </label>
                <input
                  id="settings-max-log-mb"
                  type="number"
                  min="1"
                  [(ngModel)]="maxLogMb"
                  data-testid="input-max-log-mb"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
                />
              </div>

              <div class="flex flex-col gap-1.5">
                <label
                  for="settings-max-rotated-files"
                  class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
                >
                  Arquivos mantidos (1 a 20)
                </label>
                <input
                  id="settings-max-rotated-files"
                  type="number"
                  min="1"
                  max="20"
                  [(ngModel)]="maxRotatedFiles"
                  data-testid="input-max-rotated-files"
                  class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
                />
              </div>
            </div>

            <div class="flex flex-wrap items-center gap-3">
              <lsm-action-button
                variant="secondary"
                icon="cleaning_services"
                testId="btn-clean-logs"
                (pressed)="cleanLogs()"
              >
                Limpar logs antigos
              </lsm-action-button>
              @if (cleanResult(); as res) {
                <span class="font-mono-tabular text-[12px] font-medium text-[var(--lsm-status-active)]">
                  {{ res }}
                </span>
              }
            </div>
          </section>
        </div>

        <!-- Coluna Direita -->
        <aside class="flex flex-col gap-4 min-w-0">
          <!-- API local -->
          <section
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-3"
          >
            <h2 class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]">
              API local
            </h2>

            <p class="m-0 text-[13px] leading-relaxed text-[var(--lsm-ink-tertiary)]">
              Outros programas consultam o status e também ligam ou trocam modelos. Pela API a troca
              do Principal é direta: o outro é parado sem pedir confirmação.
            </p>

            <div
              class="rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-chip)] px-3 py-2.5 font-mono-tabular text-[12px] leading-[1.7] text-[var(--lsm-ink-primary)] overflow-x-auto"
            >
              <div>GET 127.0.0.1:{{ previewLocalApiPort() }}/status</div>
              <div>GET 127.0.0.1:{{ previewLocalApiPort() }}/status/julia</div>
              <div class="text-[var(--lsm-ink-secondary)]">
                → &#123;"julia":"ativo","principal":"parado"&#125;
              </div>
              <div>POST 127.0.0.1:{{ previewLocalApiPort() }}/start/gemma</div>
            </div>

            <label
              class="flex items-start gap-3 p-2 rounded-[var(--lsm-radius-control)] hover:bg-[var(--lsm-surface-subtle)] transition-colors cursor-pointer"
            >
              <input
                type="checkbox"
                [(ngModel)]="localApiEnabled"
                data-testid="toggle-local-api"
                class="mt-0.5 w-4 h-4 shrink-0 accent-[var(--lsm-primary)] cursor-pointer"
              />
              <span class="flex flex-col gap-0.5">
                <span class="text-[13px] font-medium text-[var(--lsm-ink-primary)]">
                  Ativar a API local
                </span>
                <span class="text-[12px] text-[var(--lsm-ink-secondary)]">
                  Só em loopback (127.0.0.1). Porta {{ previewLocalApiPort() }}.
                </span>
              </span>
            </label>

            <div class="flex flex-col gap-1.5">
              <label
                for="settings-local-api-port"
                class="text-[12px] font-medium text-[var(--lsm-ink-secondary)]"
              >
                Porta da API local (1024 a 65535)
              </label>
              <input
                id="settings-local-api-port"
                type="number"
                min="1024"
                max="65535"
                [(ngModel)]="localApiPort"
                data-testid="input-local-api-port"
                class="min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] font-mono-tabular text-[13px] text-[var(--lsm-ink-primary)]"
              />
            </div>
          </section>

          <!-- Sem telemetria -->
          <section
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-2.5"
          >
            <h2 class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]">
              Sem telemetria
            </h2>
            <p class="m-0 text-[13px] leading-relaxed text-[var(--lsm-ink-tertiary)]">
              O app não envia dados para fora. As únicas requisições são locais, para
              <code class="font-mono-tabular text-[var(--lsm-ink-primary)]">/health</code>,
              <code class="font-mono-tabular text-[var(--lsm-ink-primary)]">/metrics</code> e
              <code class="font-mono-tabular text-[var(--lsm-ink-primary)]">/slots</code> das
              instâncias gerenciadas.
            </p>
          </section>

          <!-- Informações da build -->
          <section
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-2"
          >
            <h2 class="m-0 mb-1 text-[15px] font-semibold text-[var(--lsm-ink-primary)]">
              Informações da build
            </h2>

            <div class="flex items-center justify-between py-1.5 border-b border-[var(--lsm-border-subtle)] text-[13px]">
              <span class="text-[var(--lsm-ink-secondary)]">Versão do app</span>
              <span class="font-mono-tabular text-[var(--lsm-ink-primary)]">
                {{ store.buildInfo()?.app_version ?? '2.0.0' }}
              </span>
            </div>
            <div class="flex items-center justify-between py-1.5 border-b border-[var(--lsm-border-subtle)] text-[13px]">
              <span class="text-[var(--lsm-ink-secondary)]">Tauri</span>
              <span class="font-mono-tabular text-[var(--lsm-ink-primary)]">
                {{ store.buildInfo()?.tauri_version ?? '2.x' }}
              </span>
            </div>
            <div class="flex items-center justify-between py-1.5 border-b border-[var(--lsm-border-subtle)] text-[13px]">
              <span class="text-[var(--lsm-ink-secondary)]">Frontend</span>
              <span class="font-mono-tabular text-[var(--lsm-ink-primary)]">Angular 22</span>
            </div>
            <div class="flex items-center justify-between pt-1.5 text-[13px]">
              <span class="text-[var(--lsm-ink-secondary)]">Plataforma</span>
              <span class="font-mono-tabular text-[var(--lsm-ink-primary)]">Windows 10/11 x64</span>
            </div>
          </section>

          <!-- Backup -->
          <section
            class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] p-5 flex flex-col gap-3"
          >
            <h2 class="m-0 text-[15px] font-semibold text-[var(--lsm-ink-primary)]">
              Backup
            </h2>

            <lsm-action-button
              variant="secondary"
              icon="download"
              testId="btn-export-backup"
              class="w-full [&>button]:w-full"
              (pressed)="exportBackup()"
            >
              Exportar backup (.zip)
            </lsm-action-button>

            <lsm-action-button
              variant="secondary"
              icon="upload"
              testId="btn-import-backup"
              class="w-full [&>button]:w-full"
              (pressed)="importBackup()"
            >
              Restaurar backup (.zip)
            </lsm-action-button>

            <p class="m-0 text-[12px] text-[var(--lsm-ink-secondary)]">
              Ao restaurar, os perfis são recarregados.
            </p>
          </section>
        </aside>
      </div>
    </div>
  `,
})
export class SettingsViewComponent implements OnInit {
  readonly store = inject(InstancesStore);
  private readonly api = inject(TauriClientService);

  readonly globalExecutablePath = signal('');
  readonly minimizeToTray = signal(true);
  readonly autostartEnabled = signal(false);
  readonly vramReserveGb = signal(2);
  readonly vramToleranceMb = signal(500);
  readonly startupTimeoutSecs = signal(120);
  readonly maxLogMb = signal(10);
  readonly maxRotatedFiles = signal(5);
  readonly localApiEnabled = signal(false);
  readonly localApiPort = signal(DEFAULT_LOCAL_API_PORT);

  readonly cleanResult = signal<string | null>(null);
  readonly saving = signal(false);

  protected readonly previewLocalApiPort = computed(() => {
    const port = Number(this.localApiPort());
    if (Number.isFinite(port) && port >= 1024 && port <= 65535) {
      return Math.trunc(port);
    }
    return DEFAULT_LOCAL_API_PORT;
  });

  constructor() {
    effect(() => {
      const s = this.store.settings();
      if (s) {
        this.applySettings(s);
      }
    });
  }

  async ngOnInit(): Promise<void> {
    const s = this.store.settings();
    if (s) {
      this.applySettings(s);
    }
    try {
      const osAuto = await this.api.getAutostartEnabled();
      this.autostartEnabled.set(osAuto);
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  private applySettings(s: AppSettings): void {
    this.globalExecutablePath.set(s.global_executable_path ?? '');
    this.minimizeToTray.set(s.minimize_to_tray_on_close);
    this.autostartEnabled.set(s.autostart_enabled);
    this.vramReserveGb.set(Number((s.vram_context_reserve_bytes / BYTES_PER_GIB).toFixed(2)));
    this.vramToleranceMb.set(Math.round(s.vram_tolerance_bytes / BYTES_PER_MIB));
    this.startupTimeoutSecs.set(s.startup_timeout_secs);
    this.maxLogMb.set(Math.round(s.max_shell_log_bytes / BYTES_PER_MIB));
    this.maxRotatedFiles.set(s.max_rotated_files);
    this.localApiEnabled.set(s.local_api_enabled);
    this.localApiPort.set(s.local_api_port || DEFAULT_LOCAL_API_PORT);
  }

  async browseExecutable(): Promise<void> {
    const path = await this.api.pickFile(
      'Selecionar executável do llama-server',
      ['exe'],
      'Executável',
    );
    if (path) {
      this.globalExecutablePath.set(path);
    }
  }

  async save(): Promise<void> {
    this.store.actionError.set(null);
    this.saving.set(true);
    const current = this.store.settings();
    const payload: AppSettings = {
      schema_version: current?.schema_version ?? 2,
      global_executable_path: this.globalExecutablePath().trim(),
      autostart_enabled: this.autostartEnabled(),
      minimize_to_tray_on_close: this.minimizeToTray(),
      vram_context_reserve_bytes: Math.round(Number(this.vramReserveGb()) * BYTES_PER_GIB),
      vram_tolerance_bytes: Math.round(Number(this.vramToleranceMb()) * BYTES_PER_MIB),
      startup_timeout_secs: Math.round(Number(this.startupTimeoutSecs())),
      max_shell_log_bytes: Math.round(Number(this.maxLogMb()) * BYTES_PER_MIB),
      max_rotated_files: Math.round(Number(this.maxRotatedFiles())),
      local_api_enabled: this.localApiEnabled(),
      local_api_port: Math.round(Number(this.localApiPort())),
    };

    try {
      const updated = await this.api.updateSettings(payload);
      await this.api.setAutostart(this.autostartEnabled());
      this.store.settings.set(updated);
      this.applySettings(updated);
      this.store.showToast('Configurações salvas.');
    } catch (err) {
      this.store.handleError(err);
    } finally {
      this.saving.set(false);
    }
  }

  async openFolder(): Promise<void> {
    try {
      await this.api.openDataFolder();
    } catch (err) {
      this.store.handleError(err);
    }
  }

  async cleanLogs(): Promise<void> {
    try {
      const res = await this.api.cleanOldLogs();
      const mb = (res.freed_bytes / BYTES_PER_MIB).toFixed(2);
      this.cleanResult.set(`${res.deleted_files} arquivo(s) removido(s) (${mb} MB liberados).`);
    } catch (err) {
      this.store.handleError(err);
    }
  }

  async exportBackup(): Promise<void> {
    const path = await this.api.pickSaveFile(
      'Exportar Backup de Configurações',
      'llama-server-manager-backup.zip',
      ['zip'],
      'Pacote ZIP',
    );
    if (!path) return;
    try {
      await this.api.exportBackupZip(path);
      this.store.showToast('Backup .zip exportado.');
    } catch (err) {
      this.store.handleError(err);
    }
  }

  async importBackup(): Promise<void> {
    const path = await this.api.pickFile(
      'Restaurar Backup (.zip)',
      ['zip'],
      'Pacote ZIP',
    );
    if (!path) return;
    try {
      const count = await this.api.importBackupZip(path);
      await this.store.reloadAll();
      this.store.showToast(`Backup restaurado (${count} perfil(is)).`);
    } catch (err) {
      this.store.handleError(err);
    }
  }
}
