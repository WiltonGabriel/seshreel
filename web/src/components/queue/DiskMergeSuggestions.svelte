<script lang="ts">
  import { Merge } from 'lucide-svelte';
  import { formatTimer } from '../../lib/api';
  import type { RecoverableRecording } from '../../lib/types';

  export interface MergeGroup {
    id: string;
    reason: string;
    items: RecoverableRecording[];
    totalDuration: number;
    suggestedGameId: number | null;
  }

  interface Props {
    groups: MergeGroup[];
    merging: boolean;
    onSelectGroup: (group: MergeGroup) => void;
    onMergeGroup: (paths: string[], gameId: number | null) => Promise<void>;
  }

  let { groups, merging, onSelectGroup, onMergeGroup }: Props = $props();
</script>

{#if groups.length > 0}
  <div class="flex flex-col gap-2">
    {#each groups as group (group.id)}
      <div
        class="flex flex-wrap items-center justify-between gap-3 rounded-2xl px-4 py-3"
        style="background: var(--sr-accent-soft); border: 1px solid rgba(109, 93, 252, 0.25)"
      >
        <div class="flex min-w-0 items-center gap-2.5">
          <Merge size={15} style="color: var(--sr-accent)" />
          <div class="min-w-0">
            <span class="sr-font-display block text-xs font-semibold" style="color: var(--sr-text)">
              Podem ser unidos · {group.items.length} vídeos
              {#if group.totalDuration > 0}
                <span class="sr-font-mono font-normal" style="color: var(--sr-text-muted)">
                  ({formatTimer(Math.round(group.totalDuration))})
                </span>
              {/if}
            </span>
            <span class="block truncate text-[11px]" style="color: var(--sr-text-muted)">
              {group.reason}: {group.items.map((i) => i.file_name).join(' → ')}
            </span>
          </div>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onclick={() => onSelectGroup(group)}
            class="sr-spring sr-font-display cursor-pointer rounded-full px-3 py-1.5 text-[11px] font-semibold"
            style="background: var(--sr-surface-low); color: var(--sr-text)"
          >
            Selecionar
          </button>
          <button
            type="button"
            disabled={merging}
            onclick={() => void onMergeGroup(group.items.map((i) => i.file_path), group.suggestedGameId)}
            class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-1.5 text-[11px] font-semibold text-white disabled:opacity-60"
            style="background: var(--sr-accent)"
          >
            <Merge size={12} />
            {merging ? 'Unindo…' : 'Unir e enviar pra Fila'}
          </button>
        </div>
      </div>
    {/each}
  </div>
{/if}
