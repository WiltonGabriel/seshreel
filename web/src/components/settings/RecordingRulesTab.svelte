<script lang="ts">
  import { ChevronDown, ChevronUp, FolderOpen } from 'lucide-svelte';
  import { api } from '../../lib/api';
  import type { AppConfig } from '../../lib/types';
  import ToggleSwitch from '../common/ToggleSwitch.svelte';
  import SettingsCard from './SettingsCard.svelte';
  import AfkAndRemindersSection from './rules/AfkAndRemindersSection.svelte';
  import ApprovalGatesSection from './rules/ApprovalGatesSection.svelte';
  import StorageLimitsSection from './rules/StorageLimitsSection.svelte';

  interface Props {
    draft: AppConfig;
  }

  let { draft = $bindable() }: Props = $props();

  let advancedOpen = $state(false);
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
  <SettingsCard
    id="sec-recording-timers"
    title="Duração, cortes e início da gravação"
    description="Controle como gravações longas são divididas, quando finais curtos são unidos e o atraso inicial."
  >
    <div class="grid gap-4 sm:grid-cols-2">
      <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Corte automático (min)</span>
        <input
          type="number"
          min="0"
          bind:value={draft.rules.split_interval_mins}
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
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
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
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
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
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
        <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Atraso antes de gravar (s)</span>
        <input
          type="number"
          min="0"
          max="600"
          bind:value={draft.rules.start_delay_secs}
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
        <span class="text-[11px] leading-snug">Pula telas de login/carregamento (0 = imediato). Personalizável por app.</span>
      </label>
    </div>
  </SettingsCard>

  <AfkAndRemindersSection bind:draft />

  <div id="sec-approval-gates" class="scroll-mt-6">
    <ApprovalGatesSection bind:draft />
  </div>

  <div id="sec-storage-limits" class="flex flex-col gap-4 scroll-mt-6">
    <SettingsCard
      title="Proteção de disco e limpeza"
      description="Defina o mínimo de espaço livre no sistema, o teto do SeshReel e a importação automática por pasta."
    >
      <label class="grid max-w-xs gap-1.5 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Espaço livre mínimo no disco (GB)</span>
        <input
          type="number"
          min="1"
          bind:value={draft.rules.disk_guard_min_gb}
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
        <span class="text-[11px] leading-snug">Para a gravação automaticamente se o HD/SSD tiver menos que isso livre.</span>
      </label>

      <div class="flex items-center justify-between rounded-xl p-3.5" style="background: var(--sr-surface-high)">
        <div>
          <span class="text-xs font-semibold block" style="color: var(--sr-text)">Apagar .mp4 após upload</span>
          <span class="text-[11px]" style="color: var(--sr-text-muted)">Remove o arquivo local assim que confirmar no YouTube.</span>
        </div>
        <ToggleSwitch
          checked={draft.rules.delete_local_after_upload}
          label="Apagar local após upload"
          onChange={(v) => (draft.rules.delete_local_after_upload = v)}
        />
      </div>

      <div class="grid gap-1.5 rounded-xl p-3.5" style="background: var(--sr-surface-high)">
        <span class="sr-font-display text-xs font-semibold">Pasta vigiada para importação automática (opcional)</span>
        <span class="text-[11px]" style="color: var(--sr-text-muted)">
          Qualquer vídeo (.mp4, .mov, .mkv) colocado nessa pasta entra automaticamente na fila.
        </span>
        <div class="mt-1 flex gap-2">
          <input
            bind:value={draft.rules.inbox_dir}
            placeholder="~/Videos/ParaPublicar"
            class="sr-font-mono min-w-0 flex-1 rounded-xl px-3.5 py-2 text-xs outline-none"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
          />
          <button
            type="button"
            onclick={pickInbox}
            class="sr-spring sr-font-display flex shrink-0 cursor-pointer items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold"
            style="background: var(--sr-surface-low); color: var(--sr-text)"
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
    </SettingsCard>

    <StorageLimitsSection bind:draft />
  </div>

  <SettingsCard
    id="sec-smart-pause"
    title="Pausa inteligente e desempenho"
    description="Evite disputar CPU com jogos abertos ou tela cheia durante edição e upload."
  >
    <div class="grid gap-3 sm:grid-cols-2">
      <div class="flex items-center justify-between rounded-xl p-3.5" style="background: var(--sr-surface-high)">
        <span class="text-xs font-medium">Pausar processamento com app aberto</span>
        <ToggleSwitch
          checked={draft.rules.smart_pause_on_game}
          label="Pausar com jogo aberto"
          onChange={(v) => (draft.rules.smart_pause_on_game = v)}
        />
      </div>
      <div class="flex items-center justify-between rounded-xl p-3.5" style="background: var(--sr-surface-high)">
        <span class="text-xs font-medium">Pausar em tela cheia</span>
        <ToggleSwitch
          checked={draft.rules.smart_pause_fullscreen}
          label="Pausar em tela cheia"
          onChange={(v) => (draft.rules.smart_pause_fullscreen = v)}
        />
      </div>
      <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Limite de CPU (%)</span>
        <input
          type="number"
          min="30"
          max="100"
          bind:value={draft.rules.smart_pause_cpu_threshold}
          class="sr-font-mono rounded-xl px-3.5 py-2 text-sm outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>
    </div>

    <div class="pt-1">
      <button
        type="button"
        onclick={() => (advancedOpen = !advancedOpen)}
        class="sr-spring flex cursor-pointer items-center gap-1.5 text-xs font-semibold"
        style="color: var(--sr-text-muted)"
      >
        {#if advancedOpen}
          <ChevronUp size={14} />
        {:else}
          <ChevronDown size={14} />
        {/if}
        <span>Opções avançadas do detector e rede</span>
      </button>

      {#if advancedOpen}
        <div class="mt-3 grid gap-3 sm:grid-cols-3">
          <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
            <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Intervalo do detector (s)</span>
            <input
              type="number"
              min="1"
              bind:value={draft.rules.watcher_poll_secs}
              class="sr-font-mono rounded-xl px-3.5 py-2 text-sm outline-none"
              style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
            />
          </label>
          <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
            <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Tolerância ao fechar (s)</span>
            <input
              type="number"
              min="1"
              bind:value={draft.rules.watcher_exit_debounce_secs}
              class="sr-font-mono rounded-xl px-3.5 py-2 text-sm outline-none"
              style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
            />
          </label>
          <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
            <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Banda de upload (MB/s, 0 = livre)</span>
            <input
              type="number"
              min="0"
              bind:value={draft.rules.upload_bandwidth_limit_mbps}
              class="sr-font-mono rounded-xl px-3.5 py-2 text-sm outline-none"
              style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
            />
          </label>
        </div>
      {/if}
    </div>
  </SettingsCard>
</div>
