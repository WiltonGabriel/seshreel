<script lang="ts">
  import { Loader2, Merge } from 'lucide-svelte';
  import type { FinalizingStatus } from '../../lib/types';

  interface Props {
    finalizing: FinalizingStatus;
  }

  let { finalizing }: Props = $props();

  const isMerging = $derived(finalizing.stage === 'merging');
  const hasPct = $derived(finalizing.percent != null && finalizing.percent >= 0);
  const pct = $derived(Math.min(100, Math.max(0, Math.round(finalizing.percent ?? 0))));

  function formatBytes(bytes: number): string {
    if (bytes <= 0) return '';
    const gb = bytes / (1024 * 1024 * 1024);
    if (gb >= 1) return `${gb.toFixed(2)} GB`;
    return `${Math.max(1, Math.round(bytes / (1024 * 1024)))} MB`;
  }

  const stageLabel = $derived.by(() => {
    switch (finalizing.stage) {
      case 'flushing_obs':
        return 'Finalizando no OBS';
      case 'probing':
        return 'Analisando segmentos';
      case 'merging':
        return 'Unindo partes';
      case 'queueing':
        return 'Enviando para a fila';
      default:
        return 'Finalizando gravação';
    }
  });
</script>

<div
  class="flex flex-col gap-3 rounded-3xl px-6 py-5"
  style="background: linear-gradient(135deg, rgba(109, 93, 252, 0.14), var(--sr-surface-low) 60%, rgba(245, 158, 11, 0.08)); border: 1px solid rgba(109, 93, 252, 0.35); color: var(--sr-text)"
>
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="flex items-center gap-3">
      <div
        class="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl"
        style="background: var(--sr-accent-soft); color: var(--sr-accent)"
      >
        {#if isMerging}
          <Merge size={20} />
        {:else}
          <Loader2 size={20} class="animate-spin" />
        {/if}
      </div>
      <div class="flex flex-col gap-0.5">
        <div class="flex flex-wrap items-center gap-2">
          <span
            class="sr-font-display rounded-full px-2.5 py-0.5 text-[10px] font-semibold uppercase tracking-wider"
            style="background: var(--sr-accent-soft); color: var(--sr-accent)"
          >
            {stageLabel}
          </span>
          {#if finalizing.segment_count > 1}
            <span
              class="sr-font-mono rounded-full px-2 py-0.5 text-[10px]"
              style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
            >
              {finalizing.segment_count} segmentos
            </span>
          {/if}
        </div>
        <span class="sr-font-display text-lg font-bold tracking-tight">
          {finalizing.game_name}
        </span>
        <span class="text-xs" style="color: var(--sr-text-muted)">
          {finalizing.detail}
        </span>
      </div>
    </div>

    <div class="flex items-center gap-3 sr-font-mono text-xs" style="color: var(--sr-text-muted)">
      {#if finalizing.speed}
        <span>{finalizing.speed}</span>
      {/if}
      {#if finalizing.output_size_bytes > 0 && finalizing.total_source_bytes > 0}
        <span>{formatBytes(finalizing.output_size_bytes)} / {formatBytes(finalizing.total_source_bytes)}</span>
      {/if}
      {#if hasPct}
        <span class="text-sm font-semibold" style="color: var(--sr-text)">{pct}%</span>
      {/if}
    </div>
  </div>

  <div class="h-2 overflow-hidden rounded-full" style="background: var(--sr-surface-high)">
    {#if hasPct}
      <div
        class="sr-shimmer-ribbon h-full rounded-full transition-all duration-300"
        style="width: {pct}%"
      ></div>
    {:else}
      <div class="sr-shimmer-ribbon h-full w-2/5 rounded-full"></div>
    {/if}
  </div>
</div>
