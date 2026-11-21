import { Component, inject, OnInit, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { InstancesStore } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import { AppSettings } from '../types/ipc';

@Component({
  selector: 'app-settings-view',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="flex flex-col gap-5" data-testid="settings-view">
      <div class="flex flex-col md:flex-row md:items-center justify-between gap-3">
        <div>
          <h1 class="text-2xl font-semibold text-[#dae2fd] tracking-tight">
            Configurações do Aplicativo
          </h1>
          <p class="text-xs text-[#bdc8d1]">
            Integração com Windows, proteção de VRAM, retenção de logs locais e backup.
          </p>
        </div>

        <button
          type="button"
          data-testid="btn-save-settings"
          (click)="save()"
          class="px-4 py-2 rounded-lg bg-[#38bdf8] hover:bg-[#7bd0ff] text-[#00354a] text-xs font-semibold cursor-pointer"
        >
          Salvar Alterações
        </button>
      </div>

      @if (store.actionError(); as err) {
        <div class="p-3 rounded-lg bg-[#93000a]/40 border border-[#ffb4ab]/40 text-xs text-[#ffdad6]">
          {{ err.message }}
        </div>
      }

      <div class="grid grid-cols-1 lg:grid-cols-12 gap-5">
        <div class="lg:col-span-8 flex flex-col gap-4">
          <!-- Windows Integration -->
          <section class="rounded-xl bg-[#131b2e] border border-white/10 p-4 flex flex-col gap-3">
            <div class="flex items-center justify-between">
              <h2 class="text-sm font-semibold text-[#dae2fd]">Integração com Windows</h2>
              <span class="font-mono-tabular text-[10px] text-[#8ed5ff]">WIN32 / TRAY</span>
            </div>

            <label class="flex items-center justify-between gap-3 p-2.5 rounded-lg bg-[#060e20]/50 cursor-pointer">
              <div>
                <div class="text-xs font-medium text-[#dae2fd]">
                  Minimizar para a Bandeja (System Tray) ao fechar
                </div>
                <div class="text-[11px] text-[#87929a]">
                  Com instâncias ativas, fechar a janela mantém os servidores rodando em segundo plano.
                </div>
              </div>
              <input type="checkbox" [(ngModel)]="minimizeToTray" class="w-4 h-4 accent-[#38bdf8]" />
            </label>

            <label class="flex items-center justify-between gap-3 p-2.5 rounded-lg bg-[#060e20]/50 cursor-pointer">
              <div>
                <div class="text-xs font-medium text-[#dae2fd]">
                  Iniciar com o Windows <span class="font-mono-tabular text-[10px] text-[#87929a]">(OPT-IN)</span>
                </div>
                <div class="text-[11px] text-[#87929a]">
                  Desativado por padrão; quando ligado, inicia o gerenciador no login do Windows.
                </div>
              </div>
              <input
                type="checkbox"
                [(ngModel)]="autostartEnabled"
                data-testid="toggle-autostart"
                class="w-4 h-4 accent-[#38bdf8]"
              />
            </label>
          </section>

          <!-- Process & VRAM Guard -->
          <section class="rounded-xl bg-[#131b2e] border border-white/10 p-4 flex flex-col gap-3">
            <div class="flex items-center justify-between">
              <h2 class="text-sm font-semibold text-[#dae2fd]">Ciclo de Vida, Segurança & VRAM</h2>
              <span class="font-mono-tabular text-[10px] text-[#56e5a9]">CONSTITUIÇÃO II & VII</span>
            </div>

            <div class="p-3 rounded-lg bg-[#30c88f]/10 border border-[#56e5a9]/25 text-xs text-[#bdc8d1]">
              <strong class="text-[#56e5a9]">Encerramento obrigatório ao sair:</strong> clicar em "Encerrar Tudo e Sair"
              finaliza toda a árvore de processos via Windows Job Object (<code class="font-mono-tabular">TerminateJobObject</code>),
              garantindo zero processos órfãos.
            </div>

            <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div class="flex flex-col gap-1">
                <label class="text-xs text-[#bdc8d1]">Reserva mínima de VRAM p/ contexto (GB, mín. 2)</label>
                <input
                  type="number"
                  min="2"
                  step="0.5"
                  [(ngModel)]="vramReserveGb"
                  data-testid="input-vram-reserve"
                  class="px-3 py-2 rounded-lg bg-[#060e20] border border-white/10 font-mono-tabular text-xs text-[#dae2fd]"
                />
              </div>

              <div class="flex flex-col gap-1">
                <label class="text-xs text-[#bdc8d1]">Tempo limite de inicialização (15–600 s)</label>
                <input
                  type="number"
                  min="15"
                  max="600"
                  [(ngModel)]="startupTimeoutSecs"
                  class="px-3 py-2 rounded-lg bg-[#060e20] border border-white/10 font-mono-tabular text-xs text-[#dae2fd]"
                />
              </div>
            </div>
          </section>

          <!-- Storage & Logs -->
          <section class="rounded-xl bg-[#131b2e] border border-white/10 p-4 flex flex-col gap-3">
            <div class="flex items-center justify-between">
              <h2 class="text-sm font-semibold text-[#dae2fd]">Armazenamento Local & Logs</h2>
              <span class="font-mono-tabular text-[10px] text-[#87929a]">%APPDATA%</span>
            </div>

            <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-2 p-2.5 rounded-lg bg-[#060e20]/60">
              <div class="min-w-0">
                <div class="text-[11px] text-[#87929a]">Diretório de Dados, Perfis e Logs</div>
                <div class="font-mono-tabular text-xs text-[#dae2fd] truncate">
                  {{ store.buildInfo()?.data_dir ?? '%APPDATA%\\LlamaServerManager' }}
                </div>
              </div>
              <button
                type="button"
                (click)="openFolder()"
                class="px-3 py-1.5 rounded-lg bg-[#222a3d] hover:bg-[#31394d] text-xs text-[#dae2fd] shrink-0 cursor-pointer"
              >
                Abrir Pasta no Explorer
              </button>
            </div>

            <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div class="flex flex-col gap-1">
                <label class="text-xs text-[#bdc8d1]">Tamanho máx. por arquivo de log (MB, mín. 1)</label>
                <input
                  type="number"
                  min="1"
                  [(ngModel)]="maxLogMb"
                  class="px-3 py-2 rounded-lg bg-[#060e20] border border-white/10 font-mono-tabular text-xs text-[#dae2fd]"
                />
              </div>

              <div class="flex flex-col gap-1">
                <label class="text-xs text-[#bdc8d1]">Arquivos rotacionados mantidos (1–20)</label>
                <input
                  type="number"
                  min="1"
                  max="20"
                  [(ngModel)]="maxRotatedFiles"
                  class="px-3 py-2 rounded-lg bg-[#060e20] border border-white/10 font-mono-tabular text-xs text-[#dae2fd]"
                />
              </div>
            </div>

            <div class="flex flex-wrap gap-2">
              <button
                type="button"
                (click)="cleanLogs()"
                class="px-3 py-1.5 rounded-lg bg-[#222a3d] hover:bg-[#31394d] text-xs text-[#ffb4ab] cursor-pointer"
              >
                Limpar Logs Antigos
              </button>
              @if (cleanResult(); as res) {
                <span class="self-center font-mono-tabular text-[11px] text-[#56e5a9]">
                  {{ res }}
                </span>
              }
            </div>
          </section>
        </div>

        <!-- Right Sidebar Cards -->
        <div class="lg:col-span-4 flex flex-col gap-4">
          <section class="rounded-xl bg-[#131b2e] border border-white/10 p-4 flex flex-col gap-2.5">
            <div class="flex items-center justify-between">
              <span class="text-sm font-semibold text-[#dae2fd]">100% Local-First & Offline</span>
              <span class="font-mono-tabular text-[10px] px-2 py-0.5 rounded-full bg-[#30c88f]/20 text-[#56e5a9]">
                ZERO TELEMETRIA
              </span>
            </div>
            <p class="text-xs text-[#bdc8d1] leading-relaxed">
              Sem envio de analytics ou relatórios externos. As únicas requisições de rede ocorrem localmente
              (<code class="font-mono-tabular text-[#8ed5ff]">/health</code>,
              <code class="font-mono-tabular text-[#8ed5ff]">/metrics</code> e
              <code class="font-mono-tabular text-[#8ed5ff]">/slots</code>) contra as instâncias gerenciadas.
            </p>
          </section>

          <section class="rounded-xl bg-[#131b2e] border border-white/10 p-4 flex flex-col gap-3">
            <h2 class="text-sm font-semibold text-[#dae2fd]">Informações da Build</h2>
            <div class="flex flex-col gap-1.5 text-xs font-mono-tabular">
              <div class="flex justify-between">
                <span class="text-[#87929a]">Versão do App</span>
                <span class="text-[#dae2fd]">v{{ store.buildInfo()?.app_version ?? '1.0.0' }}</span>
              </div>
              <div class="flex justify-between">
                <span class="text-[#87929a]">Tauri Core</span>
                <span class="text-[#8ed5ff]">v{{ store.buildInfo()?.tauri_version ?? '2.x' }}</span>
              </div>
              <div class="flex justify-between">
                <span class="text-[#87929a]">Frontend</span>
                <span class="text-[#56e5a9]">Angular 22</span>
              </div>
              <div class="flex justify-between">
                <span class="text-[#87929a]">Plataforma</span>
                <span class="text-[#dae2fd]">Windows 10/11 x64</span>
              </div>
            </div>

            <div class="pt-2 border-t border-white/10 flex flex-col gap-2">
              <button
                type="button"
                (click)="exportBackup()"
                class="w-full px-3 py-2 rounded-lg bg-[#222a3d] hover:bg-[#31394d] text-xs font-semibold text-[#dae2fd] cursor-pointer"
              >
                Exportar Backup (.zip)
              </button>
              <button
                type="button"
                (click)="importBackup()"
                class="w-full px-3 py-2 rounded-lg bg-[#171f33] hover:bg-[#222a3d] border border-white/10 text-xs text-[#bdc8d1] cursor-pointer"
              >
                Restaurar Backup (.zip)
              </button>
            </div>
          </section>
        </div>
      </div>
    </div>
  `,
})
export class SettingsViewComponent implements OnInit {
  readonly store = inject(InstancesStore);
  private readonly api = inject(TauriClientService);

  minimizeToTray = true;
  autostartEnabled = false;
  vramReserveGb = 2;
  startupTimeoutSecs = 120;
  maxLogMb = 10;
  maxRotatedFiles = 5;
  readonly cleanResult = signal<string | null>(null);

  async ngOnInit(): Promise<void> {
    const s = this.store.settings();
    if (s) {
      this.applySettings(s);
    }
    try {
      const osAuto = await this.api.getAutostartEnabled();
      this.autostartEnabled = osAuto;
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  private applySettings(s: AppSettings): void {
    this.minimizeToTray = s.minimize_to_tray_on_close;
    this.autostartEnabled = s.autostart_enabled;
    this.vramReserveGb = Number((s.vram_context_reserve_bytes / 1024 ** 3).toFixed(2));
    this.startupTimeoutSecs = s.startup_timeout_secs;
    this.maxLogMb = Math.round(s.max_shell_log_bytes / (1024 * 1024));
    this.maxRotatedFiles = s.max_rotated_files;
  }

  async save(): Promise<void> {
    this.store.actionError.set(null);
    const current = this.store.settings();
    const payload: AppSettings = {
      schema_version: current?.schema_version ?? 1,
      autostart_enabled: this.autostartEnabled,
      minimize_to_tray_on_close: this.minimizeToTray,
      max_shell_log_bytes: Math.round(Number(this.maxLogMb) * 1024 * 1024),
      max_rotated_files: Number(this.maxRotatedFiles),
      startup_timeout_secs: Number(this.startupTimeoutSecs),
      vram_context_reserve_bytes: Math.round(Number(this.vramReserveGb) * 1024 ** 3),
    };

    try {
      const updated = await this.api.updateSettings(payload);
      await this.api.setAutostart(this.autostartEnabled);
      this.store.settings.set(updated);
      this.applySettings(updated);
      this.store.showToast('Configurações salvas.');
    } catch (err) {
      this.store.handleError(err);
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
      const mb = (res.freed_bytes / (1024 * 1024)).toFixed(2);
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
