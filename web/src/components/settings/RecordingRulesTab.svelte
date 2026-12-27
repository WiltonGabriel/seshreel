<script lang="ts">
  import { FolderOpen } from 'lucide-svelte';
  import { api } from '../../lib/api';
  import type { AppConfig } from '../../lib/types';
  import ToggleSwitch from '../common/ToggleSwitch.svelte';

  interface Props {
    draft: AppConfig;
  }

  let { draft = $bindable() }: Props = $props();

  let discardUnit = $state<'secs' | 'mins'>('secs');
  const discardDisplay = $derived(
    discardUnit === 'mins'
      ? Math.round((draft.rules.min_session_discard_secs / 60) * 10) / 10
      : draft.rules.min_session_discard_secs
  );
  function setDiscardDisplay(raw: number) {
    const val = Math.max(0, Number(raw) || 0);
    draft.rules.min_session_discard_secs = discardUnit === 'mins' ? Math.round(val * 60) : Math.round(val);
  }
  const discardConflictsShort = $derived(
    draft.editing?.auto_detect_shorts &&
      draft.rules.min_session_discard_secs >= (draft.editing?.short_max_duration_secs ?? 180)
  );

  const inboxConflictsOutput = $derived.by(() => {
    const inbox = (draft.rules.inbox_dir ?? '').trim().replace(/[\\/]+$/, '').toLowerCase();
    if (!inbox) return false;
    const out = (draft.destination.local_output_dir ?? '').trim().replace(/[\\/]+$/, '').toLowerCase();
    if (out && inbox === out) return true;
    return inbox.endsWith('/seshreel') || inbox.endsWith('\\seshreel');
  });

  async function pickInbox() {
    const dir = await api.pickDirectory();
    if (dir) draft.rules.inbox_dir = dir;
  }
</script>

<div class="flex flex-col gap-5">
  <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Corte automático (min)</span>
      <input
        type="number"
        min="0"
        bind:value={draft.rules.split_interval_mins}
        class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
      <span class="text-[11px] leading-snug">Divide gravações longas em episódios a cada X min (0 = desativa).</span>
    </label>

    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Junção de final curto (min)</span>
      <input
        type="number"
        min="1"
        bind:value={draft.rules.short_tail_merge_mins}
        class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
      <span class="text-[11px] leading-snug">Se a última parte for menor que isso, une ao episódio anterior sem re-encodar.</span>
    </label>

    <div class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <div class="flex items-center justify-between gap-2">
        <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Descarte de gravação curta</span>
        <div class="flex rounded-full p-0.5 text-[10px] font-semibold" style="background: var(--sr-surface-high)">
          <button
            type="button"
            onclick={() => (discardUnit = 'secs')}
            class="cursor-pointer rounded-full px-2 py-0.5"
            style={discardUnit === 'secs' ? 'background: var(--sr-accent); color: #fff;' : 'color: var(--sr-text-muted);'}
          >seg</button>
          <button
            type="button"
            onclick={() => (discardUnit = 'mins')}
            class="cursor-pointer rounded-full px-2 py-0.5"
            style={discardUnit === 'mins' ? 'background: var(--sr-accent); color: #fff;' : 'color: var(--sr-text-muted);'}
          >min</button>
        </div>
      </div>
      <input
        type="number"
        min="0"
        step={discardUnit === 'mins' ? '0.5' : '1'}
        value={discardDisplay}
        oninput={(e) => setDiscardDisplay(Number((e.currentTarget as HTMLInputElement).value))}
        class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
      <span class="text-[11px] leading-snug">
        Só vale para gravações do OBS (não descarta Shorts enviados manualmente).
      </span>
      {#if discardConflictsShort}
        <span class="text-[10px] font-semibold" style="color: var(--sr-warning)">
          Atenção: está maior/igual ao limite de Shorts ({draft.editing.short_max_duration_secs}s).
        </span>
      {/if}
    </div>

    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Espaço livre mínimo no disco (GB)</span>
      <input
        type="number"
        min="1"
        bind:value={draft.rules.disk_guard_min_gb}
        class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
      <span class="text-[11px] leading-snug">Para a gravação automaticamente se o HD/SSD tiver menos que isso livre.</span>
    </label>

    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Intervalo do detector (s)</span>
      <input
        type="number"
        min="1"
        bind:value={draft.rules.watcher_poll_secs}
        class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
      <span class="text-[11px] leading-snug">Frequência de checagem de apps abertos (modo OBS).</span>
    </label>

    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Tolerância ao fechar (s)</span>
      <input
        type="number"
        min="1"
        bind:value={draft.rules.watcher_exit_debounce_secs}
        class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
      <span class="text-[11px] leading-snug">Espera X s após o app fechar antes de encerrar a gravação.</span>
    </label>

    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Atraso antes de gravar (s)</span>
      <input
        type="number"
        min="0"
        max="600"
        bind:value={draft.rules.start_delay_secs}
        class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
      <span class="text-[11px] leading-snug">Útil para pular tela de login/carregamento (0 = imediato). Pode ser personalizado em cada app.</span>
    </label>
  </div>

  <!-- Step-by-step manual gates (pre-edit and pre-publish) -->
  <div class="flex flex-col gap-3.5 rounded-2xl p-5" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
    <div>
      <span class="sr-font-display block text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text)">
        Aprovação manual por etapa (na Fila)
      </span>
      <span class="text-[11px]" style="color: var(--sr-text-muted)">
        Controle separadamente se quer confirmar na Fila antes de iniciar a edição e antes de enviar para o YouTube.
      </span>
    </div>

    <div class="grid gap-3 sm:grid-cols-2">
      <div class="flex flex-col gap-2.5 rounded-xl p-3.5" style="background: var(--sr-surface-high)">
        <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
          <span class="sr-font-display font-semibold" style="color: var(--sr-text)">1. Antes de editar (após gravar)</span>
          <select
            value={draft.rules.post_record_edit_mode ?? 'auto_delay'}
            onchange={(e) => {
              draft.rules.post_record_edit_mode = (e.currentTarget as HTMLSelectElement).value as 'auto_delay' | 'wait_confirmation';
            }}
            class="rounded-xl px-3 py-2 text-xs outline-none"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
          >
            <option value="auto_delay">Aguardar tempo e editar automaticamente</option>
            <option value="wait_confirmation">Aguardar meu clique na Fila para editar</option>
          </select>
        </label>

        {#if (draft.rules.post_record_edit_mode ?? 'auto_delay') === 'auto_delay'}
          <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
            <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Atraso antes de editar (s)</span>
            <input
              type="number"
              min="10"
              max="3600"
              value={draft.rules.edit_start_delay_secs ?? 15}
              oninput={(e) => {
                draft.rules.edit_start_delay_secs = Math.max(0, Number((e.currentTarget as HTMLInputElement).value) || 0);
              }}
              class="sr-font-mono rounded-xl px-3 py-1.5 text-xs outline-none"
              style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
            />
          </label>
        {:else}
          <span class="text-[11px] leading-snug" style="color: var(--sr-text-muted)">
            O vídeo fica parado na Fila após gravar para você ver o bruto e clicar em Iniciar edição.
          </span>
        {/if}
      </div>

      <div class="flex flex-col justify-between gap-2.5 rounded-xl p-3.5" style="background: var(--sr-surface-high)">
        <div class="flex items-start justify-between gap-3">
          <div>
            <span class="sr-font-display block text-xs font-semibold" style="color: var(--sr-text)">
              2. Antes de enviar para o YouTube
            </span>
            <span class="mt-1 block text-[11px] leading-snug" style="color: var(--sr-text-muted)">
              Pausa na Fila após a edição para você assistir ao vídeo, ajustar título/descrição e clicar manualmente para enviar ao YouTube.
            </span>
          </div>
          <ToggleSwitch
            checked={draft.rules.review_before_publish}
            label="Confirmar manualmente antes de enviar para o YouTube"
            onChange={(v) => (draft.rules.review_before_publish = v)}
          />
        </div>
      </div>
    </div>

    <div class="grid gap-2.5 sm:grid-cols-3">
      <div class="flex items-center justify-between gap-2 rounded-xl px-3.5 py-2.5" style="background: var(--sr-surface-high)">
        <span class="text-xs">Avisar ao entrar em edição</span>
        <ToggleSwitch
          checked={draft.rules.notify_on_edit_start ?? true}
          label="Notificar início da edição"
          onChange={(v) => (draft.rules.notify_on_edit_start = v)}
        />
      </div>
      <div class="flex items-center justify-between gap-2 rounded-xl px-3.5 py-2.5" style="background: var(--sr-surface-high)">
        <span class="text-xs">Abrir app ao terminar</span>
        <ToggleSwitch
          checked={draft.rules.focus_window_on_record_end ?? false}
          label="Abrir janela ao terminar gravação"
          onChange={(v) => (draft.rules.focus_window_on_record_end = v)}
        />
      </div>
      <div class="flex items-center justify-between gap-2 rounded-xl px-3.5 py-2.5" style="background: var(--sr-surface-high)">
        <span class="text-xs">Checar tela preta/mudo antes de subir</span>
        <ToggleSwitch
          checked={draft.rules.pre_upload_health_check ?? true}
          label="Checagem rápida pré-upload"
          onChange={(v) => (draft.rules.pre_upload_health_check = v)}
        />
      </div>
    </div>
  </div>

  <!-- App storage quota -->
  <div class="flex flex-col gap-3 rounded-2xl p-5" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div>
        <span class="sr-font-display block text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text)">
          Limite máximo de armazenamento do SeshReel
        </span>
        <span class="text-[11px]" style="color: var(--sr-text-muted)">
          Controla quanto espaço as pastas do app podem ocupar (0 = ilimitado). Em 80% você recebe aviso.
        </span>
      </div>
      <div class="flex flex-wrap gap-1.5">
        {#each [0, 50, 100, 250] as preset}
          <button
            type="button"
            onclick={() => (draft.rules.max_app_storage_gb = preset)}
            class="sr-spring sr-font-mono cursor-pointer rounded-full px-3 py-1 text-[11px] font-semibold"
            style={draft.rules.max_app_storage_gb === preset
              ? 'background: var(--sr-accent); color: #fff;'
              : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
          >
            {preset === 0 ? 'Ilimitado' : `${preset} GB`}
          </button>
        {/each}
      </div>
    </div>

    <div class="grid gap-3 sm:grid-cols-3">
      <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Teto do app (GB)</span>
        <input
          type="number"
          min="0"
          bind:value={draft.rules.max_app_storage_gb}
          class="sr-font-mono rounded-xl px-3.5 py-2 text-sm outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>

      <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Ao atingir o limite</span>
        <select
          bind:value={draft.rules.max_app_storage_action}
          class="rounded-xl px-3 py-2 text-sm outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        >
          <option value="warn">Só avisar (notificação + alerta)</option>
          <option value="pause">Pausar novas gravações</option>
          <option value="cleanup_uploaded">Apagar antigos já enviados ao YouTube</option>
        </select>
      </label>

      <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Retenção após upload (dias)</span>
        <input
          type="number"
          min="0"
          bind:value={draft.rules.retention_days_after_upload}
          class="sr-font-mono rounded-xl px-3.5 py-2 text-sm outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>
    </div>
  </div>

  <!-- Optional watched inbox folder -->
  <div class="grid gap-1.5 rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
    <span class="sr-font-display text-xs font-semibold">Pasta vigiada para importação automática (opcional)</span>
    <span class="text-[11px]" style="color: var(--sr-text-muted)">
      Qualquer vídeo (.mp4, .mov, .mkv) colocado nessa pasta entra automaticamente na fila de edição e upload.
    </span>
    <div class="mt-1 flex gap-2">
      <input
        bind:value={draft.rules.inbox_dir}
        placeholder="~/Videos/ParaPublicar"
        class="sr-font-mono min-w-0 flex-1 rounded-xl px-3.5 py-2 text-xs outline-none"
        style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
      <button
        type="button"
        onclick={pickInbox}
        class="sr-spring sr-font-display flex shrink-0 cursor-pointer items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold"
        style="background: var(--sr-surface-high); color: var(--sr-text)"
      >
        <FolderOpen size={13} />
        Escolher
      </button>
    </div>
    {#if inboxConflictsOutput}
      <span class="text-[11px] font-semibold" style="color: var(--sr-warning)">
        Atenção: escolha uma pasta diferente da pasta de gravação do OBS/SeshReel para evitar importar vídeos em andamento.
      </span>
    {/if}
  </div>

  <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
    <div>
      <span class="text-sm block">Apagar .mp4 após upload</span>
      <span class="text-[11px]" style="color: var(--sr-text-muted)">Remove o arquivo local assim que confirmar no YouTube.</span>
    </div>
    <ToggleSwitch
      checked={draft.rules.delete_local_after_upload}
      label="Apagar local após upload"
      onChange={(v) => (draft.rules.delete_local_after_upload = v)}
    />
  </div>

  <div class="flex flex-col gap-3 pt-1">
    <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
      Pausa inteligente e banda
    </span>
    <div class="grid gap-3 sm:grid-cols-2">
      <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
        <span class="text-sm">Pausar processamento com app aberto</span>
        <ToggleSwitch
          checked={draft.rules.smart_pause_on_game}
          label="Pausar com jogo aberto"
          onChange={(v) => (draft.rules.smart_pause_on_game = v)}
        />
      </div>
      <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
        <span class="text-sm">Pausar em tela cheia</span>
        <ToggleSwitch
          checked={draft.rules.smart_pause_fullscreen}
          label="Pausar em tela cheia"
          onChange={(v) => (draft.rules.smart_pause_fullscreen = v)}
        />
      </div>
      <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Limite de CPU (%)</span>
        <input
          type="number"
          min="30"
          max="100"
          bind:value={draft.rules.smart_pause_cpu_threshold}
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>
      <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Banda de upload (MB/s, 0 = livre)</span>
        <input
          type="number"
          min="0"
          bind:value={draft.rules.upload_bandwidth_limit_mbps}
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>
    </div>
  </div>
</div>
