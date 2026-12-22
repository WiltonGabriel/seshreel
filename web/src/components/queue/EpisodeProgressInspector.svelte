<script lang="ts">
  import { ChevronDown, ChevronUp, FastForward, Film, Pause, Play, Terminal } from 'lucide-svelte';
  import { formatTimer } from '../../lib/api';
  import type { Episode, EpisodeLiveProgress } from '../../lib/types';
  import ConfirmButton from '../common/ConfirmButton.svelte';

  interface Props {
    episode: Episode;
    progress: EpisodeLiveProgress;
    onTogglePause: (id: string) => Promise<void>;
    onSkipEdit: (id: string) => Promise<void>;
    onOpenSource: (id: string) => Promise<void>;
  }

  let { episode, progress, onTogglePause, onSkipEdit, onOpenSource }: Props = $props();
  let expanded = $state(false);
  let busy = $state(false);

  const isEditingStage = $derived(progress.stage === 'editing' || progress.stage === 'subtitling');
  const pct = $derived(Math.min(100, Math.max(0, Math.round(progress.percent || 0))));

  function formatBytes(bytes: number): string {
    if (bytes <= 0) return '';
    const gb = bytes / (1024 * 1024 * 1024);
    if (gb >= 1) return `${gb.toFixed(2)} GB`;
    return `${Math.max(1, Math.round(bytes / (1024 * 1024)))} MB`;
  }

  async function handlePause() {
    if (busy) return;
    busy = true;
    try {
      await onTogglePause(episode.id);
    } finally {
      busy = false;
    }
  }
</script>

<div class="mt-4 flex flex-col gap-2">
  <button
    type="button"
    onclick={() => (expanded = !expanded)}
    class="flex w-full cursor-pointer flex-col gap-1.5 rounded-xl p-2.5 text-left transition-colors"
    style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)"
  >
    <div class="flex flex-wrap items-center justify-between gap-2 text-[11px]">
      <div class="flex flex-wrap items-center gap-2">
        <span class="sr-font-mono font-semibold" style="color: var(--sr-text)">{pct}%</span>
        {#if progress.encoder}
          <span
            class="rounded-full px-2 py-0.5 text-[10px] font-semibold"
            style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
          >
            {progress.encoder}
          </span>
        {/if}
        {#if progress.paused_by_game}
          <span class="rounded-full px-2 py-0.5 text-[10px] font-semibold" style="background: var(--sr-warning-soft); color: var(--sr-warning)">
            Pausado (jogo aberto)
          </span>
        {:else if progress.paused_by_user}
          <span class="rounded-full px-2 py-0.5 text-[10px] font-semibold" style="background: var(--sr-warning-soft); color: var(--sr-warning)">
            Pausado
          </span>
        {/if}
      </div>
      <div class="flex items-center gap-2 sr-font-mono text-[10px]" style="color: var(--sr-text-muted)">
        {#if progress.speed}<span>{progress.speed}</span>{/if}
        {#if progress.fps != null && progress.fps > 0}<span>{progress.fps.toFixed(0)} fps</span>{/if}
        {#if progress.eta_secs != null && progress.eta_secs > 0}
          <span>~{formatTimer(progress.eta_secs)}</span>
        {/if}
        {#if progress.output_size_bytes > 0}
          <span>{formatBytes(progress.output_size_bytes)}</span>
        {/if}
        <span class="flex items-center gap-1" style="color: var(--sr-accent)">
          <Terminal size={12} />
          {#if expanded}<ChevronUp size={12} />{:else}<ChevronDown size={12} />{/if}
        </span>
      </div>
    </div>
    <div class="h-2 overflow-hidden rounded-full" style="background: var(--sr-surface-high)">
      <div
        class="sr-shimmer-ribbon h-full rounded-full transition-all duration-300"
        style="width: {pct}%"
      ></div>
    </div>
  </button>

  {#if expanded}
    <div
      class="flex flex-col gap-2.5 rounded-xl p-3"
      style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)"
    >
      <div class="flex flex-wrap items-center gap-2">
        {#if isEditingStage}
          <button
            type="button"
            disabled={busy}
            onclick={() => void handlePause()}
            class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold"
            style="background: var(--sr-surface-high); color: var(--sr-text)"
          >
            {#if progress.paused_by_user}
              <Play size={11} />
              Retomar
            {:else}
              <Pause size={11} />
              Pausar
            {/if}
          </button>
          <ConfirmButton
            label="Pular edição (usar original)"
            confirmLabel="Pular agora?"
            danger={true}
            onConfirm={() => onSkipEdit(episode.id)}
            class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold"
            style="background: var(--sr-warning-soft); color: var(--sr-warning)"
          >
            {#snippet icon()}
              <FastForward size={11} />
            {/snippet}
          </ConfirmButton>
        {/if}
        <button
          type="button"
          onclick={() => void onOpenSource(episode.id)}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          <Film size={11} />
          Ver vídeo bruto
        </button>
      </div>

      <div
        class="sr-font-mono max-h-40 overflow-y-auto rounded-lg p-2.5 text-[10px] leading-relaxed"
        style="background: rgba(15, 23, 42, 0.85); color: #CBD5E1"
      >
        {#if progress.logs.length === 0}
          <span class="opacity-60">Aguardando saída do processo…</span>
        {:else}
          {#each progress.logs as line}
            <div class="break-all">{line}</div>
          {/each}
        {/if}
      </div>
    </div>
  {/if}
</div>
