<script lang="ts">
  import { Clock, Loader2, Merge, Square } from 'lucide-svelte';
  import { formatTimer } from '../../lib/api';
  import type { LiveRecordingStatus } from '../../lib/types';
  import ConfirmButton from './ConfirmButton.svelte';

  interface Props {
    recording: LiveRecordingStatus;
    onGoToQueue: () => void;
    onStop: () => void;
  }

  let { recording, onGoToQueue, onStop }: Props = $props();

  const finalizing = $derived(!recording.active ? recording.finalizing ?? null : null);
  const pending = $derived(
    !recording.active && !finalizing && recording.pending_start_in_secs != null && recording.pending_game_name
      ? { secs: recording.pending_start_in_secs, game: recording.pending_game_name }
      : null
  );
  const isMerging = $derived(finalizing?.stage === 'merging');
  const pct = $derived(
    finalizing?.percent != null ? Math.min(100, Math.max(0, Math.round(finalizing.percent))) : null
  );
</script>

{#if recording.active}
  <div
    class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-2xl px-4 py-2.5"
    style="background: linear-gradient(90deg, rgba(255, 107, 74, 0.2), var(--sr-surface-low)); border: 1px solid rgba(255, 107, 74, 0.45); color: var(--sr-text)"
  >
    <div class="flex flex-wrap items-center gap-2.5 min-w-0">
      <span
        class="anim-rec-pulse inline-flex h-2.5 w-2.5 shrink-0 rounded-full"
        style="background: var(--sr-coral)"
      ></span>
      <span
        class="sr-font-display rounded-full px-2 py-0.5 text-[10px] font-bold uppercase tracking-wider"
        style="background: rgba(255, 107, 74, 0.2); color: var(--sr-coral)"
      >
        Gravando
      </span>
      <span class="sr-font-display truncate text-sm font-semibold">
        {recording.game_name ?? 'Sessão ativa'}
      </span>
      {#if recording.episode_number != null}
        <span
          class="sr-font-mono rounded-full px-2 py-0.5 text-[10px]"
          style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
        >
          #{String(recording.episode_number).padStart(2, '0')}
        </span>
      {/if}
      <span class="sr-font-mono text-sm font-semibold" style="color: var(--sr-coral)">
        {formatTimer(recording.elapsed_secs)}
      </span>
    </div>

    <div class="flex shrink-0 items-center gap-2">
      <button
        type="button"
        onclick={onGoToQueue}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-semibold"
        style="background: var(--sr-surface-high); color: var(--sr-text)"
      >
        Ir para Fila
      </button>
      {#if recording.elapsed_secs >= 60}
        <ConfirmButton
          label="Parar"
          confirmLabel="Parar?"
          danger={true}
          onConfirm={onStop}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold text-white"
          style="background: var(--sr-coral)"
        >
          {#snippet icon()}
            <Square size={11} fill="currentColor" />
          {/snippet}
        </ConfirmButton>
      {:else}
        <button
          type="button"
          onclick={onStop}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold text-white"
          style="background: var(--sr-coral)"
        >
          <Square size={11} fill="currentColor" />
          <span>Parar</span>
        </button>
      {/if}
    </div>
  </div>
{:else if finalizing}
  <div
    class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-2xl px-4 py-2.5"
    style="background: linear-gradient(90deg, rgba(109, 93, 252, 0.16), var(--sr-surface-low)); border: 1px solid rgba(109, 93, 252, 0.4); color: var(--sr-text)"
  >
    <div class="flex flex-wrap items-center gap-2.5 min-w-0">
      {#if isMerging}
        <Merge size={15} style="color: var(--sr-accent)" />
      {:else}
        <Loader2 size={15} class="animate-spin" style="color: var(--sr-accent)" />
      {/if}
      <span
        class="sr-font-display rounded-full px-2 py-0.5 text-[10px] font-bold uppercase tracking-wider"
        style="background: var(--sr-accent-soft); color: var(--sr-accent)"
      >
        {isMerging ? 'Unindo partes' : 'Finalizando gravação'}
      </span>
      <span class="sr-font-display truncate text-sm font-semibold">
        {finalizing.game_name}
      </span>
      {#if pct != null}
        <span class="sr-font-mono text-xs font-semibold" style="color: var(--sr-accent)">
          {pct}%
        </span>
      {/if}
    </div>

    <button
      type="button"
      onclick={onGoToQueue}
      class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-semibold"
      style="background: var(--sr-surface-high); color: var(--sr-text)"
    >
      Ver na Fila
    </button>
  </div>
{:else if pending}
  <div
    class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-2xl px-4 py-2.5"
    style="background: var(--sr-warning-soft); border: 1px solid rgba(245, 158, 11, 0.4); color: var(--sr-text)"
  >
    <div class="flex items-center gap-2 text-xs">
      <Clock size={14} style="color: var(--sr-warning)" />
      <span>
        Iniciando gravação de <strong>{pending.game}</strong> em
        <strong class="sr-font-mono">{pending.secs}s</strong>…
      </span>
    </div>

    <button
      type="button"
      onclick={onGoToQueue}
      class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-semibold"
      style="background: var(--sr-surface-low); color: var(--sr-text)"
    >
      Ir para Fila
    </button>
  </div>
{/if}
