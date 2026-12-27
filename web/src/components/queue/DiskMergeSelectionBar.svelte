<script lang="ts">
  import { ArrowDown, ArrowUp, Merge } from 'lucide-svelte';
  import { formatTimer } from '../../lib/api';
  import type { Game, RecoverableRecording } from '../../lib/types';

  interface Props {
    items: RecoverableRecording[];
    games: Game[];
    batchGameId: number | null;
    deleteOriginals: boolean;
    merging: boolean;
    onGameChange: (id: number) => void;
    onDeleteOriginalsChange: (checked: boolean) => void;
    onMove: (index: number, delta: -1 | 1) => void;
    onClear: () => void;
    onSendSeparate: () => Promise<void>;
    onMerge: () => Promise<void>;
  }

  let {
    items,
    games,
    batchGameId,
    deleteOriginals,
    merging,
    onGameChange,
    onDeleteOriginalsChange,
    onMove,
    onClear,
    onSendSeparate,
    onMerge
  }: Props = $props();

  const totalDuration = $derived(
    items.reduce((acc, it) => acc + (it.duration_secs ?? 0), 0)
  );
  const totalSize = $derived(items.reduce((acc, it) => acc + it.size_bytes, 0));

  function formatFileSize(bytes: number): string {
    if (bytes <= 0) return '';
    const gb = bytes / (1024 * 1024 * 1024);
    if (gb >= 1) return `${gb.toFixed(1)} GB`;
    return `${Math.max(1, Math.round(bytes / (1024 * 1024)))} MB`;
  }
</script>

{#if items.length >= 2}
  <div
    class="flex flex-col gap-3 rounded-2xl p-4"
    style="background: var(--sr-surface-low); border: 1px solid var(--sr-accent)"
  >
    <div class="flex flex-wrap items-center justify-between gap-2">
      <span class="sr-font-display text-xs font-semibold">
        {items.length} vídeos selecionados
        {#if totalDuration > 0}
          <span class="sr-font-mono font-normal" style="color: var(--sr-text-muted)">
            · {formatTimer(Math.round(totalDuration))}
          </span>
        {/if}
        <span class="sr-font-mono font-normal" style="color: var(--sr-text-muted)">
          · {formatFileSize(totalSize)}
        </span>
      </span>
      <button
        type="button"
        onclick={onClear}
        class="cursor-pointer text-[11px] font-semibold"
        style="color: var(--sr-text-muted)"
      >
        Limpar seleção
      </button>
    </div>

    <div class="flex flex-col gap-1.5">
      {#each items as item, idx (item.file_path)}
        <div
          class="flex items-center justify-between gap-2 rounded-xl px-3 py-1.5 text-xs"
          style="background: var(--sr-surface-high)"
        >
          <span class="sr-font-mono truncate">
            <strong>{idx + 1}.</strong> {item.file_name}
          </span>
          <div class="flex shrink-0 items-center gap-1">
            <button
              type="button"
              disabled={idx === 0}
              onclick={() => onMove(idx, -1)}
              aria-label="Mover para cima"
              class="cursor-pointer rounded-full p-1 disabled:opacity-30"
              style="background: var(--sr-surface-low)"
            >
              <ArrowUp size={12} />
            </button>
            <button
              type="button"
              disabled={idx === items.length - 1}
              onclick={() => onMove(idx, 1)}
              aria-label="Mover para baixo"
              class="cursor-pointer rounded-full p-1 disabled:opacity-30"
              style="background: var(--sr-surface-low)"
            >
              <ArrowDown size={12} />
            </button>
          </div>
        </div>
      {/each}
    </div>

    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="flex flex-wrap items-center gap-3">
        {#if games.length > 0}
          <select
            value={batchGameId ?? games[0]?.id}
            onchange={(e) => onGameChange(Number((e.currentTarget as HTMLSelectElement).value))}
            aria-label="App ou jogo dos vídeos unidos"
            class="rounded-full px-3 py-1.5 text-[11px] outline-none"
            style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
          >
            {#each games as g}
              <option value={g.id}>{g.name}</option>
            {/each}
          </select>
        {/if}
        <label class="flex cursor-pointer items-center gap-1.5 text-[11px]" style="color: var(--sr-text-muted)">
          <input
            type="checkbox"
            checked={deleteOriginals}
            onchange={(e) => onDeleteOriginalsChange((e.currentTarget as HTMLInputElement).checked)}
          />
          <span>Apagar originais após unir</span>
        </label>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <button
          type="button"
          disabled={merging}
          onclick={() => void onSendSeparate()}
          class="sr-spring sr-font-display cursor-pointer rounded-full px-3 py-1.5 text-[11px] font-semibold disabled:opacity-60"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          Enviar separados
        </button>
        <button
          type="button"
          disabled={merging}
          onclick={() => void onMerge()}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-1.5 text-[11px] font-semibold text-white disabled:opacity-60"
          style="background: var(--sr-accent)"
        >
          <Merge size={12} />
          {merging ? 'Iniciando união…' : `Unir ${items.length} vídeos e enviar pra Fila`}
        </button>
      </div>
    </div>
  </div>
{/if}
