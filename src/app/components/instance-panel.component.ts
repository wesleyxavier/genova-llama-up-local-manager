import {
  ChangeDetectionStrategy,
  Component,
  computed,
  ElementRef,
  inject,
  signal,
  viewChildren,
} from '@angular/core';
import { InstancesStore } from '../services/instances.store';
import { TauriClientService } from '../services/tauri-client.service';
import { UptimeClockService } from '../services/uptime-clock.service';
import {
  HealthCheckResult,
  InstanceState,
  ProcessingMode,
  Profile,
  ProfileRole,
} from '../types/ipc';
import { ActionButtonComponent } from '../ui/action-button.component';
import { EmptyStateComponent } from '../ui/empty-state.component';
import { IconComponent } from '../ui/icon.component';
import { StatusPillComponent, StatusPillTone } from '../ui/status-pill.component';
import { AlertBannerComponent } from './alert-banner.component';
import { GpuStatusBarComponent } from './gpu-status-bar.component';

interface StatusPresentation {
  label: string;
  tone: StatusPillTone;
  icon?: string;
}

const ROLE_LABELS: Record<ProfileRole, string> = {
  principal: 'Principal',
  embedding: 'Embedding',
  auxiliary: 'Auxiliar',
};

const ROLE_CHIP_CLASSES: Record<ProfileRole, string> = {
  principal:
    'bg-[var(--lsm-surface-subtle)] text-[var(--lsm-primary)] border-[var(--lsm-border-control)]',
  embedding:
    'bg-[var(--lsm-surface-subtle)] text-[var(--lsm-accent-ram)] border-[var(--lsm-border-chip)]',
  auxiliary:
    'bg-[var(--lsm-surface-subtle)] text-[var(--lsm-ink-tertiary)] border-[var(--lsm-border-chip)]',
};

const MODE_LABELS: Record<ProcessingMode, string> = {
  gpu: 'GPU',
  cpu_only: 'CPU',
  hybrid: 'Híbrido',
};

@Component({
  selector: 'app-instance-panel',
  standalone: true,
  imports: [
    AlertBannerComponent,
    GpuStatusBarComponent,
    ActionButtonComponent,
    StatusPillComponent,
    IconComponent,
    EmptyStateComponent,
  ],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    class: 'block w-full',
    '(document:keydown.escape)': 'onDocumentEscape()',
    '(document:click)': 'onDocumentClick($event)',
  },
  template: `
    <div class="flex flex-col gap-5 max-w-[1216px] w-full mx-auto">
      <!-- Cabeçalho -->
      <header class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex flex-wrap items-center gap-3 min-w-0">
          <h1 class="m-0 text-[22px] font-semibold tracking-tight text-[var(--lsm-ink-primary)]">
            Instâncias
          </h1>
          <lsm-status-pill
            [tone]="store.activeInstancesCount() > 0 ? 'active' : 'neutral'"
            [label]="summaryLabel()"
          />
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <lsm-action-button variant="secondary" icon="refresh" (pressed)="store.reloadAll()">
            Atualizar
          </lsm-action-button>
          <lsm-action-button
            variant="primary"
            icon="add"
            testId="btn-open-profiles"
            (pressed)="store.activeTab.set('profiles')"
          >
            Novo perfil
          </lsm-action-button>
        </div>
      </header>

      <!-- Alertas Críticos -->
      @if (store.unacknowledgedAlerts().length > 0) {
        <app-alert-banner [alerts]="store.unacknowledgedAlerts()" />
      }

      <!-- Erro de Ação (ex.: bloqueio de VRAM, porta em uso, arquivo ausente) -->
      @if (store.actionError(); as err) {
        <div
          data-testid="action-error-banner"
          role="alert"
          class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-status-error-bg)] border border-[var(--lsm-status-error-border)] p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3"
        >
          <div class="flex flex-col gap-1 min-w-0">
            <div class="flex flex-wrap items-center gap-2">
              <span
                class="font-mono-tabular text-[11px] font-semibold px-2 py-0.5 rounded-[var(--lsm-radius-chip)] bg-[var(--lsm-status-error)] text-[var(--lsm-on-primary)]"
              >
                {{ err.code }}
              </span>
              <span class="text-sm font-semibold text-[var(--lsm-status-error)]">
                Ativação bloqueada
              </span>
            </div>
            <p class="m-0 text-xs text-[var(--lsm-ink-primary)]">{{ err.message }}</p>
          </div>

          <lsm-action-button variant="secondary" (pressed)="store.actionError.set(null)">
            Fechar
          </lsm-action-button>
        </div>
      }

      <!-- Telemetria de GPU, Memória e Portas -->
      <app-gpu-status-bar />

      <!-- Lista Compacta de Instâncias Ordenadas -->
      @if (store.sortedInstances().length === 0) {
        <section data-testid="instance-list" aria-label="Lista de instâncias">
          <lsm-empty-state
            icon="dns"
            title="Nenhum perfil configurado"
            description="Crie um perfil para iniciar instâncias locais do llama-server com controle de VRAM e portas."
            ctaLabel="Novo perfil"
            (ctaClick)="store.activeTab.set('profiles')"
          />
        </section>
      } @else {
        <section
          data-testid="instance-list"
          aria-label="Lista de instâncias"
          class="rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-subtle)] shadow-[var(--lsm-shadow-card)] divide-y divide-[var(--lsm-border-subtle)]"
        >
          @for (inst of store.sortedInstances(); track inst.profile_id) {
            @let prof = profileFor(inst.profile_id);
            @let statusUi = statusPresentation(inst);

            <article
              [attr.data-testid]="'instance-row-' + inst.profile_id"
              class="p-4 flex flex-col gap-3"
            >
              <!-- Linha Principal -->
              <div class="flex flex-col lg:flex-row lg:items-center justify-between gap-3">
                <!-- Identidade e Metadados -->
                <div class="flex flex-col gap-1.5 min-w-0 flex-1">
                  <div class="flex flex-wrap items-center gap-2">
                    <lsm-status-pill
                      [attr.data-testid]="'instance-status-' + inst.profile_id"
                      [label]="statusUi.label"
                      [tone]="statusUi.tone"
                      [icon]="statusUi.icon"
                    />

                    <h2 class="m-0 text-sm font-semibold text-[var(--lsm-ink-primary)] truncate">
                      {{ inst.profile_name }}
                    </h2>

                    <span
                      class="text-[11px] font-medium px-2 py-0.5 rounded-[var(--lsm-radius-chip)] border leading-none whitespace-nowrap"
                      [class]="roleChipClass(inst.role)"
                    >
                      {{ roleLabel(inst.role) }}
                    </span>

                    @if (inst.reattached) {
                      <lsm-status-pill tone="warn" icon="link" label="Reassumida" />
                    }

                    @if (inst.memory_warning) {
                      <lsm-status-pill
                        tone="warn"
                        icon="warning"
                        label="Pouca VRAM (aviso)"
                        [attr.title]="inst.memory_warning"
                      />
                    }
                  </div>

                  <div
                    class="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs font-mono-tabular text-[var(--lsm-ink-secondary)]"
                  >
                    <span>Porta :{{ inst.port }}</span>
                    <span>{{ modeLabel(inst.processing_mode) }}</span>
                    <span>-c {{ inst.context_size }}</span>
                    @if (prof?.model_path) {
                      <span class="truncate max-w-[280px]" [title]="prof!.model_path">
                        {{ fileNameOnly(prof!.model_path) }}
                      </span>
                    }
                    @if (inst.model_size_bytes) {
                      <span>{{ formatGb(inst.model_size_bytes) }} GB</span>
                    }
                  </div>

                  @if (inst.memory_warning) {
                    <p class="m-0 text-xs text-[var(--lsm-status-warn)]">
                      {{ inst.memory_warning }}
                    </p>
                  }
                </div>

                <!-- Controles da Linha -->
                <div class="flex flex-wrap items-center gap-2 shrink-0">
                  @if (inst.status === 'active') {
                    <lsm-action-button
                      variant="ghost"
                      [icon]="isDetailsExpanded(inst.profile_id) ? 'expand_less' : 'expand_more'"
                      [ariaLabel]="
                        (isDetailsExpanded(inst.profile_id) ? 'Recolher' : 'Expandir') +
                        ' detalhes de ' +
                        inst.profile_name
                      "
                      (pressed)="toggleDetails(inst.profile_id)"
                    >
                      Detalhes
                    </lsm-action-button>

                    <lsm-action-button
                      variant="secondary"
                      icon="refresh"
                      [testId]="'btn-restart-' + inst.profile_id"
                      (pressed)="store.restartInstance(inst.profile_id)"
                    >
                      Reiniciar
                    </lsm-action-button>

                    <lsm-action-button
                      variant="secondary"
                      icon="cleaning_services"
                      [testId]="'btn-clear-kv-' + inst.profile_id"
                      (pressed)="store.eraseKvCache(inst.profile_id)"
                    >
                      Limpar KV Cache
                    </lsm-action-button>
                  }

                  @if (inst.status === 'stopped' || inst.status === 'error') {
                    <lsm-action-button
                      variant="primary"
                      icon="play_arrow"
                      [testId]="'btn-start-' + inst.profile_id"
                      [disabled]="inst.status === 'stopped' && !!inst.external_port_owner"
                      (pressed)="store.startInstance(inst.profile_id)"
                    >
                      Ativar
                    </lsm-action-button>
                  } @else {
                    <lsm-action-button
                      variant="danger"
                      icon="stop"
                      [testId]="'btn-stop-' + inst.profile_id"
                      [disabled]="inst.status === 'stopping'"
                      (pressed)="store.stopInstance(inst.profile_id)"
                    >
                      {{ inst.status === 'stopping' ? 'Encerrando...' : 'Parar' }}
                    </lsm-action-button>
                  }

                  <!-- Menu ... acessível -->
                  <div class="relative">
                    <button
                      #menuTriggerBtn
                      type="button"
                      [attr.data-testid]="'instance-menu-' + inst.profile_id"
                      [attr.data-menu-profile]="inst.profile_id"
                      aria-haspopup="menu"
                      [attr.aria-expanded]="openMenuId() === inst.profile_id"
                      [attr.aria-controls]="
                        openMenuId() === inst.profile_id
                          ? 'instance-menu-popup-' + inst.profile_id
                          : null
                      "
                      [attr.aria-label]="'Mais ações para ' + inst.profile_name"
                      (click)="toggleMenu(inst.profile_id, $event)"
                      (keydown)="onMenuTriggerKeydown($event, inst.profile_id)"
                      class="inline-flex items-center justify-center w-[var(--lsm-control-height)] min-h-[var(--lsm-control-height)] rounded-[var(--lsm-radius-control)] border border-[var(--lsm-border-control)] bg-[var(--lsm-surface)] text-[var(--lsm-ink-primary)] hover:bg-[var(--lsm-surface-subtle)] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--lsm-primary)]"
                    >
                      <lsm-icon name="more_horiz" [size]="18" />
                    </button>

                    @if (openMenuId() === inst.profile_id) {
                      <div
                        [id]="'instance-menu-popup-' + inst.profile_id"
                        role="menu"
                        [attr.aria-label]="'Ações para ' + inst.profile_name"
                        (click)="$event.stopPropagation()"
                        class="absolute right-0 top-[calc(100%+4px)] z-40 min-w-48 p-1.5 rounded-[var(--lsm-radius-card)] bg-[var(--lsm-surface)] border border-[var(--lsm-border-control)] shadow-[var(--lsm-shadow-card)] flex flex-col gap-0.5"
                      >
                        <button
                          #menuItemBtn
                          type="button"
                          role="menuitem"
                          (click)="handleMenuShell(inst.profile_id)"
                          (keydown)="onMenuItemKeydown($event, 0, inst.profile_id)"
                          class="w-full min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] text-sm text-[var(--lsm-ink-primary)] hover:bg-[var(--lsm-surface-subtle)] flex items-center gap-2 text-left cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-[var(--lsm-primary)]"
                        >
                          <lsm-icon name="terminal" [size]="17" />
                          <span>Shell</span>
                        </button>
                        <button
                          #menuItemBtn
                          type="button"
                          role="menuitem"
                          (click)="handleMenuEdit(inst.profile_id)"
                          (keydown)="onMenuItemKeydown($event, 1, inst.profile_id)"
                          class="w-full min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] text-sm text-[var(--lsm-ink-primary)] hover:bg-[var(--lsm-surface-subtle)] flex items-center gap-2 text-left cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-[var(--lsm-primary)]"
                        >
                          <lsm-icon name="edit" [size]="17" />
                          <span>Editar</span>
                        </button>
                        <button
                          #menuItemBtn
                          type="button"
                          role="menuitem"
                          (click)="handleMenuCopyUrl(inst)"
                          (keydown)="onMenuItemKeydown($event, 2, inst.profile_id)"
                          class="w-full min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] text-sm text-[var(--lsm-ink-primary)] hover:bg-[var(--lsm-surface-subtle)] flex items-center gap-2 text-left cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-[var(--lsm-primary)]"
                        >
                          <lsm-icon name="content_copy" [size]="17" />
                          <span>Copiar URL</span>
                        </button>
                        <button
                          #menuItemBtn
                          type="button"
                          role="menuitem"
                          (click)="handleMenuTest(inst.profile_id)"
                          (keydown)="onMenuItemKeydown($event, 3, inst.profile_id)"
                          class="w-full min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] text-sm text-[var(--lsm-ink-primary)] hover:bg-[var(--lsm-surface-subtle)] flex items-center gap-2 text-left cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-[var(--lsm-primary)]"
                        >
                          <lsm-icon name="monitor_heart" [size]="17" />
                          <span>Testar</span>
                        </button>
                        <button
                          #menuItemBtn
                          type="button"
                          role="menuitem"
                          (click)="handleMenuDuplicate(inst)"
                          (keydown)="onMenuItemKeydown($event, 4, inst.profile_id)"
                          class="w-full min-h-[var(--lsm-control-height)] px-3 rounded-[var(--lsm-radius-control)] text-sm text-[var(--lsm-ink-primary)] hover:bg-[var(--lsm-surface-subtle)] flex items-center gap-2 text-left cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-[var(--lsm-primary)]"
                        >
                          <lsm-icon name="file_copy" [size]="17" />
                          <span>Duplicar</span>
                        </button>
                      </div>
                    }
                  </div>
                </div>
              </div>

              <!-- Estado: Porta Ocupada Externa -->
              @if (inst.status === 'stopped' && inst.external_port_owner; as owner) {
                <div
                  role="status"
                  class="rounded-[var(--lsm-radius-control)] bg-[var(--lsm-status-warn-bg)] border border-[var(--lsm-status-warn-border)] px-3 py-2 flex flex-wrap items-center justify-between gap-2"
                >
                  <div class="flex items-center gap-2 text-xs text-[var(--lsm-status-warn)] min-w-0">
                    <lsm-icon name="warning" [size]="16" />
                    <span>
                      Porta :{{ owner.port }} ocupada por processo externo:
                      <strong class="font-semibold">{{ owner.process_name }}</strong>
                      (PID {{ owner.pid }}).
                    </span>
                  </div>
                  <lsm-action-button
                    variant="secondary"
                    icon="edit"
                    (pressed)="store.openProfileEditor(inst.profile_id)"
                  >
                    Alterar porta
                  </lsm-action-button>
                </div>
              }

              <!-- Estado: Iniciando (progresso) -->
              @if (inst.status === 'starting') {
                <div
                  class="rounded-[var(--lsm-radius-control)] bg-[var(--lsm-surface-subtle)] border border-[var(--lsm-border-chip)] px-3 py-2.5 flex flex-col gap-2"
                >
                  <div class="flex items-center justify-between gap-2 text-xs">
                    <span class="font-medium text-[var(--lsm-primary)]">
                      Inicializando processo na porta :{{ inst.port }} e aguardando /health...
                    </span>
                    <span class="font-mono-tabular text-[var(--lsm-ink-secondary)]">
                      {{ inst.pid ? 'PID ' + inst.pid : 'Alocando processo' }}
                    </span>
                  </div>
                  <div
                    role="progressbar"
                    aria-label="Iniciando instância"
                    aria-valuetext="Carregando modelo e aguardando verificação de saúde"
                    class="h-1.5 w-full rounded-full bg-[var(--lsm-border-subtle)] overflow-hidden"
                  >
                    <div
                      class="h-full w-2/5 rounded-full bg-[var(--lsm-status-starting)] animate-pulse"
                    ></div>
                  </div>
                </div>
              }

              <!-- Estado: Ativo (detalhe expansível) -->
              @if (inst.status === 'active' && isDetailsExpanded(inst.profile_id)) {
                <div
                  [attr.id]="'instance-details-' + inst.profile_id"
                  [attr.data-testid]="'instance-details-' + inst.profile_id"
                  class="rounded-[var(--lsm-radius-control)] bg-[var(--lsm-bg)] border border-[var(--lsm-border-subtle)] p-3 flex flex-col gap-3"
                >
                  <div class="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 gap-3">
                    <div class="flex flex-col gap-0.5">
                      <span class="text-[11px] font-medium text-[var(--lsm-ink-secondary)]">PID</span>
                      <span class="font-mono-tabular text-xs font-semibold text-[var(--lsm-ink-primary)]">
                        {{ inst.pid ?? '—' }}
                      </span>
                    </div>

                    <div class="flex flex-col gap-0.5">
                      <span class="text-[11px] font-medium text-[var(--lsm-ink-secondary)]">
                        Saúde /health
                      </span>
                      <span
                        class="font-mono-tabular text-xs font-semibold"
                        [class]="healthTextClass(inst)"
                      >
                        {{ healthLabel(inst) }}
                      </span>
                    </div>

                    <div class="flex flex-col gap-0.5">
                      <span class="text-[11px] font-medium text-[var(--lsm-ink-secondary)]">
                        Slots
                      </span>
                      <span class="font-mono-tabular text-xs font-semibold text-[var(--lsm-ink-primary)]">
                        {{
                          inst.telemetry
                            ? inst.telemetry.slots_active + '/' + inst.telemetry.slots_total
                            : '—'
                        }}
                      </span>
                    </div>

                    <div class="flex flex-col gap-0.5">
                      <span class="text-[11px] font-medium text-[var(--lsm-ink-secondary)]">
                        Velocidade
                      </span>
                      <span class="font-mono-tabular text-xs font-semibold text-[var(--lsm-primary)]">
                        {{
                          inst.telemetry
                            ? inst.telemetry.tokens_per_sec.toFixed(1) + ' t/s'
                            : '—'
                        }}
                      </span>
                    </div>

                    <div class="flex flex-col gap-0.5">
                      <span class="text-[11px] font-medium text-[var(--lsm-ink-secondary)]">
                        Tempo ativo
                      </span>
                      <span
                        [attr.data-testid]="'instance-uptime-' + inst.profile_id"
                        class="font-mono-tabular text-xs font-semibold text-[var(--lsm-ink-primary)]"
                      >
                        {{ clock.formatUptime(inst.activated_at_epoch_ms) }}
                      </span>
                    </div>

                    <div class="flex flex-col gap-0.5">
                      <span class="text-[11px] font-medium text-[var(--lsm-ink-secondary)]">
                        Ativado em
                      </span>
                      <span class="font-mono-tabular text-xs text-[var(--lsm-ink-primary)]">
                        {{ inst.activated_at_utc ? formatDateTime(inst.activated_at_utc) : '—' }}
                      </span>
                    </div>
                  </div>

                  <div
                    class="pt-2.5 border-t border-[var(--lsm-border-subtle)] flex flex-wrap items-center justify-between gap-2"
                  >
                    <div class="flex flex-wrap items-center gap-3 min-w-0">
                      <span class="font-mono-tabular text-xs font-medium text-[var(--lsm-primary)]">
                        http://{{ endpointHost(inst.profile_id) }}:{{ inst.port }}
                      </span>
                      @if (inst.vram_used_bytes || inst.ram_used_bytes) {
                        <span class="font-mono-tabular text-xs text-[var(--lsm-ink-secondary)]">
                          @if (inst.vram_used_bytes) {
                            VRAM {{ formatGb(inst.vram_used_bytes) }} GB
                          }
                          @if (inst.vram_used_bytes && inst.ram_used_bytes) {
                            ·
                          }
                          @if (inst.ram_used_bytes) {
                            RAM {{ formatGb(inst.ram_used_bytes) }} GB
                          }
                        </span>
                      }
                      @if (healthProbeById()[inst.profile_id]; as hc) {
                        <span
                          class="font-mono-tabular text-xs"
                          [class]="
                            hc.healthy
                              ? 'text-[var(--lsm-status-active)]'
                              : 'text-[var(--lsm-status-error)]'
                          "
                        >
                          /health: {{ hc.healthy ? '200 OK' : 'Falha' }} ({{ hc.raw_status }} ·
                          {{ hc.latency_ms }} ms)
                        </span>
                      }
                    </div>

                    <div class="flex flex-wrap items-center gap-2 shrink-0">
                      <lsm-action-button
                        variant="secondary"
                        icon="content_copy"
                        (pressed)="copyUrl(endpointHost(inst.profile_id), inst.port)"
                      >
                        Copiar URL
                      </lsm-action-button>
                      <lsm-action-button
                        variant="secondary"
                        icon="monitor_heart"
                        (pressed)="runHealthTest(inst.profile_id)"
                      >
                        Testar
                      </lsm-action-button>
                    </div>
                  </div>
                </div>
              }

              <!-- Estado: Reiniciando inline -->
              @if (inst.status === 'restarting') {
                <div
                  role="status"
                  class="rounded-[var(--lsm-radius-control)] bg-[var(--lsm-status-warn-bg)] border border-[var(--lsm-status-warn-border)] p-3 flex flex-col sm:flex-row sm:items-center justify-between gap-2.5"
                >
                  <div class="flex flex-col gap-0.5 min-w-0">
                    <div class="flex flex-wrap items-center gap-2 text-xs">
                      <span class="font-semibold text-[var(--lsm-status-warn)]">
                        Reiniciando automaticamente (tentativa {{ inst.restart_attempt }} de
                        {{ inst.max_restart_attempts }})
                      </span>
                      @if (inst.last_exit_code !== null) {
                        <span class="font-mono-tabular text-[var(--lsm-ink-tertiary)]">
                          exit={{ inst.last_exit_code }}
                        </span>
                      }
                      @if (inst.auto_restart_paused) {
                        <span class="font-semibold text-[var(--lsm-ink-primary)]">
                          · Backoff pausado
                        </span>
                      }
                    </div>
                    @if (inst.last_error) {
                      <p class="m-0 text-xs text-[var(--lsm-ink-tertiary)]">{{ inst.last_error }}</p>
                    }
                  </div>

                  <div class="flex flex-wrap items-center gap-2 shrink-0">
                    <lsm-action-button
                      variant="primary"
                      icon="fast_forward"
                      (pressed)="skipBackoff(inst.profile_id)"
                    >
                      Pular backoff
                    </lsm-action-button>
                    <lsm-action-button
                      variant="secondary"
                      [icon]="inst.auto_restart_paused ? 'play_arrow' : 'pause'"
                      (pressed)="togglePause(inst)"
                    >
                      {{ inst.auto_restart_paused ? 'Retomar' : 'Pausar' }}
                    </lsm-action-button>
                  </div>
                </div>
              }

              <!-- Estado: Erro inline -->
              @if (inst.status === 'error') {
                <div
                  role="alert"
                  class="rounded-[var(--lsm-radius-control)] bg-[var(--lsm-status-error-bg)] border border-[var(--lsm-status-error-border)] p-3 flex flex-col gap-2.5"
                >
                  <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
                    <span class="font-semibold text-[var(--lsm-status-error)]">
                      {{
                        inst.restart_attempt >= inst.max_restart_attempts
                          ? 'Falha permanente (5/5 tentativas)'
                          : 'Erro na instância'
                      }}
                    </span>
                    @if (inst.last_exit_code !== null) {
                      <span class="font-mono-tabular text-[var(--lsm-status-error)]">
                        exit={{ inst.last_exit_code }}
                      </span>
                    }
                  </div>

                  @if (inst.last_error) {
                    <p class="m-0 text-xs text-[var(--lsm-ink-primary)]">{{ inst.last_error }}</p>
                  }

                  <div class="flex flex-wrap items-center gap-2">
                    <lsm-action-button
                      variant="primary"
                      icon="restart_alt"
                      (pressed)="clearError(inst.profile_id, true)"
                    >
                      Resetar e tentar novamente
                    </lsm-action-button>
                    <lsm-action-button
                      variant="secondary"
                      icon="close"
                      (pressed)="clearError(inst.profile_id, false)"
                    >
                      Limpar falha
                    </lsm-action-button>
                    <lsm-action-button
                      variant="secondary"
                      icon="terminal"
                      [testId]="'btn-shell-' + inst.profile_id"
                      (pressed)="store.openShellFor(inst.profile_id)"
                    >
                      Ver Shell
                    </lsm-action-button>
                  </div>
                </div>
              }
            </article>
          }
        </section>
      }
    </div>
  `,
})
export class InstancePanelComponent {
  readonly store = inject(InstancesStore);
  readonly clock = inject(UptimeClockService);
  private readonly api = inject(TauriClientService);

  private readonly menuTriggerButtons = viewChildren<ElementRef<HTMLButtonElement>>('menuTriggerBtn');
  private readonly menuItemButtons = viewChildren<ElementRef<HTMLButtonElement>>('menuItemBtn');

  readonly healthProbeById = signal<Record<string, HealthCheckResult>>({});
  readonly openMenuId = signal<string | null>(null);
  private readonly detailsOverrideById = signal<Record<string, boolean>>({});

  readonly stoppedCount = computed(
    () =>
      this.store.instances().filter((i) => i.status === 'stopped' || i.status === 'error')
        .length,
  );

  readonly summaryLabel = computed(() => {
    const active = this.store.activeInstancesCount();
    const stopped = this.stoppedCount();
    const activeText = active === 1 ? '1 ativa' : `${active} ativas`;
    const stoppedText = stopped === 1 ? '1 parada' : `${stopped} paradas`;
    return `${activeText} · ${stoppedText}`;
  });

  profileFor(profileId: string): Profile | undefined {
    return this.store.profiles().find((p) => p.id === profileId);
  }

  endpointHost(profileId: string): string {
    return this.profileFor(profileId)?.host || '127.0.0.1';
  }

  roleLabel(role: ProfileRole): string {
    return ROLE_LABELS[role] ?? 'Auxiliar';
  }

  roleChipClass(role: ProfileRole): string {
    return ROLE_CHIP_CLASSES[role] ?? ROLE_CHIP_CLASSES.auxiliary;
  }

  modeLabel(mode: ProcessingMode): string {
    return MODE_LABELS[mode] ?? 'GPU';
  }

  fileNameOnly(path: string): string {
    if (!path) return '';
    const parts = path.split(/[\\/]/);
    return parts[parts.length - 1] || path;
  }

  formatGb(bytes: number): string {
    return (bytes / 1024 ** 3).toFixed(2);
  }

  formatDateTime(iso: string): string {
    const d = new Date(iso);
    return Number.isNaN(d.getTime()) ? iso : d.toLocaleString('pt-BR');
  }

  isDetailsExpanded(profileId: string): boolean {
    const override = this.detailsOverrideById()[profileId];
    return override !== undefined ? override : true;
  }

  toggleDetails(profileId: string): void {
    const next = !this.isDetailsExpanded(profileId);
    this.detailsOverrideById.update((map) => ({ ...map, [profileId]: next }));
  }

  statusPresentation(inst: InstanceState): StatusPresentation {
    if (inst.status === 'stopped' && inst.external_port_owner) {
      return { label: 'Porta ocupada externa', tone: 'warn', icon: 'warning' };
    }
    switch (inst.status) {
      case 'active':
        if (inst.processing_mode === 'cpu_only') {
          return { label: 'Ativo (CPU)', tone: 'active' };
        }
        if (inst.processing_mode === 'hybrid') {
          return { label: 'Ativo (Híbrido)', tone: 'active' };
        }
        return { label: 'Ativo', tone: 'active' };
      case 'starting':
        return { label: 'Iniciando', tone: 'primary', icon: 'hourglass_top' };
      case 'restarting':
        return {
          label: `Reiniciando (${inst.restart_attempt}/${inst.max_restart_attempts})`,
          tone: 'warn',
          icon: 'autorenew',
        };
      case 'stopping':
        return { label: 'Encerrando', tone: 'neutral', icon: 'stop_circle' };
      case 'error':
        return { label: 'Erro', tone: 'error', icon: 'error' };
      default:
        return { label: 'Parado', tone: 'neutral' };
    }
  }

  healthLabel(inst: InstanceState): string {
    const probe = this.healthProbeById()[inst.profile_id];
    if (probe) {
      return probe.healthy
        ? `200 OK (${probe.latency_ms} ms)`
        : `Falha (${probe.raw_status})`;
    }
    if (inst.status === 'active') return '200 OK';
    if (inst.status === 'starting' || inst.status === 'restarting') return '503 Carregando';
    if (inst.status === 'error') return 'Erro';
    return 'Offline';
  }

  healthTextClass(inst: InstanceState): string {
    const probe = this.healthProbeById()[inst.profile_id];
    if (probe && !probe.healthy) return 'text-[var(--lsm-status-error)]';
    if (inst.status === 'active') return 'text-[var(--lsm-status-active)]';
    if (inst.status === 'starting' || inst.status === 'restarting') {
      return 'text-[var(--lsm-status-warn)]';
    }
    if (inst.status === 'error') return 'text-[var(--lsm-status-error)]';
    return 'text-[var(--lsm-ink-secondary)]';
  }

  toggleMenu(profileId: string, event: MouseEvent): void {
    event.stopPropagation();
    const next = this.openMenuId() === profileId ? null : profileId;
    this.openMenuId.set(next);
    if (next) {
      queueMicrotask(() => {
        this.menuItemButtons()[0]?.nativeElement.focus();
      });
    }
  }

  onMenuTriggerKeydown(event: KeyboardEvent, profileId: string): void {
    if (event.key === 'ArrowDown' || event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      this.openMenuId.set(profileId);
      queueMicrotask(() => {
        this.menuItemButtons()[0]?.nativeElement.focus();
      });
    }
  }

  onMenuItemKeydown(event: KeyboardEvent, currentIndex: number, profileId: string): void {
    const items = this.menuItemButtons();
    const count = items.length;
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
      case 'Tab':
        this.openMenuId.set(null);
        return;
      case 'Escape':
        event.preventDefault();
        this.closeMenuAndRestoreFocus(profileId);
        return;
      default:
        return;
    }

    event.preventDefault();
    items[nextIndex]?.nativeElement.focus();
  }

  onDocumentEscape(): void {
    const current = this.openMenuId();
    if (current) {
      this.closeMenuAndRestoreFocus(current);
    }
  }

  onDocumentClick(event: MouseEvent): void {
    const current = this.openMenuId();
    if (!current) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest(`[data-menu-profile="${current}"]`)) {
      return;
    }
    this.openMenuId.set(null);
  }

  private closeMenuAndRestoreFocus(profileId: string): void {
    this.openMenuId.set(null);
    const trigger = this.menuTriggerButtons().find(
      (btn) => btn.nativeElement.dataset['menuProfile'] === profileId,
    );
    trigger?.nativeElement.focus();
  }

  handleMenuShell(profileId: string): void {
    this.openMenuId.set(null);
    this.store.openShellFor(profileId);
  }

  handleMenuEdit(profileId: string): void {
    this.openMenuId.set(null);
    this.store.openProfileEditor(profileId);
  }

  async handleMenuCopyUrl(inst: InstanceState): Promise<void> {
    this.openMenuId.set(null);
    await this.copyUrl(this.endpointHost(inst.profile_id), inst.port);
  }

  async handleMenuTest(profileId: string): Promise<void> {
    this.openMenuId.set(null);
    await this.runHealthTest(profileId);
  }

  async handleMenuDuplicate(inst: InstanceState): Promise<void> {
    this.openMenuId.set(null);
    const existingNames = new Set(this.store.profiles().map((p) => p.name.toLowerCase()));
    let candidateName = `${inst.profile_name} (Cópia)`;
    let suffix = 2;
    while (existingNames.has(candidateName.toLowerCase())) {
      candidateName = `${inst.profile_name} (Cópia ${suffix})`;
      suffix += 1;
    }
    const nextPort = await this.store.suggestNextPort(inst.role);
    await this.store.duplicateProfile(inst.profile_id, candidateName, nextPort);
  }

  async copyUrl(host: string, port: number): Promise<void> {
    const url = `http://${host}:${port}`;
    await navigator.clipboard.writeText(url);
    this.store.showToast(`URL copiada: ${url}`);
  }

  async runHealthTest(profileId: string): Promise<void> {
    try {
      const res = await this.api.testInstanceHealth(profileId);
      this.healthProbeById.update((m) => ({ ...m, [profileId]: res }));
    } catch (err) {
      this.store.handleError(err);
    }
  }

  async skipBackoff(profileId: string): Promise<void> {
    try {
      await this.api.skipRestartBackoff(profileId);
    } catch (err) {
      this.store.handleError(err);
    }
  }

  async togglePause(inst: InstanceState): Promise<void> {
    try {
      await this.api.toggleAutoRestartPause(inst.profile_id, !inst.auto_restart_paused);
    } catch (err) {
      this.store.handleError(err);
    }
  }

  async clearError(profileId: string, retryNow: boolean): Promise<void> {
    try {
      await this.api.clearInstanceError(profileId, retryNow);
    } catch (err) {
      this.store.handleError(err);
    }
  }
}
