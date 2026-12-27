<script lang="ts">
  import { ChevronDown, ChevronUp, HardDrive, Play, RefreshCw, Trash2 } from 'lucide-svelte';
  import { formatTimer } from '../../lib/api';
  import type { Game, RecoverableRecording } from '../../lib/types';
  import ConfirmButton from '../common/ConfirmButton.svelte';
  import DiskMergeSelectionBar from './DiskMergeSelectionBar.svelte';
  import DiskMergeSuggestions, { type MergeGroup } from './DiskMergeSuggestions.svelte';

  interface Props {
    items: RecoverableRecording[];
    games: Game[];
    scanning: boolean;
    onRefresh: () => Promise<void>;
    onSendSingle: (item: RecoverableRecording, gameId: number | null) => Promise<void>;
    onIgnore: (filePath: string) => void;
    onOpenVideo: (filePath: string) => Promise<void>;
    onDeleteVideo: (filePath: string) => Promise<void>;
    onMerge: (filePaths: string[], gameId: number | null, deleteOriginals: boolean) => Promise<void>;
  }

  let {
    items,
    games,
    scanning,
    onRefresh,
    onSendSingle,
    onIgnore,
    onOpenVideo,
    onDeleteVideo,
    onMerge
  }: Props = $props();

  let open = $state(true);
  let selectedPaths = $state<string[]>([]);
  let itemGames = $state<Record<string, number>>({});
  let batchGameId = $state<number | null>(null);
  let deleteOriginals = $state(false);
  let busyPath = $state<string | null>(null);
  let merging = $state(false);

  const visibleItemsByPath = $derived(
    new Map(items.map((item) => [item.file_path, item]))
  );

  const selectedItems = $derived(
    selectedPaths
      .map((p) => visibleItemsByPath.get(p))
      .filter((x): x is RecoverableRecording => x != null)
  );

  const mergeGroups = $derived.by(() => {
    const map = new Map<string, RecoverableRecording[]>();
    for (const item of items) {
      if (!item.merge_group_id) continue;
      const arr = map.get(item.merge_group_id) ?? [];
      arr.push(item);
      map.set(item.merge_group_id, arr);
    }
    const groups: MergeGroup[] = [];
    for (const [id, list] of map.entries()) {
      if (list.length < 2) continue;
      const ordered = [...list].sort(
        (a, b) => new Date(a.modified_at).getTime() - new Date(b.modified_at).getTime()
      );
      groups.push({
        id,
        reason: ordered[0].merge_reason ?? 'Gravados em sequência',
        items: ordered,
        totalDuration: ordered.reduce((acc, it) => acc + (it.duration_secs ?? 0), 0),
        suggestedGameId: ordered[0].suggested_game_id ?? games[0]?.id ?? null
      });
    }
    return groups;
  });

  function gameFor(item: RecoverableRecording): number | null {
    return itemGames[item.file_path] ?? item.suggested_game_id ?? games[0]?.id ?? null;
  }

  function formatFileSize(bytes: number): string {
    if (bytes <= 0) return '';
    const gb = bytes / (1024 * 1024 * 1024);
    if (gb >= 1) return `${gb.toFixed(1)} GB`;
    return `${Math.max(1, Math.round(bytes / (1024 * 1024)))} MB`;
  }

  function formatDate(iso: string): string {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return '';
    return d.toLocaleString('pt-BR', {
      day: '2-digit',
      month: '2-digit',
      hour: '2-digit',
      minute: '2-digit'
    });
  }

  function toggleSelect(path: string) {
    if (selectedPaths.includes(path)) {
      selectedPaths = selectedPaths.filter((p) => p !== path);
    } else {
      selectedPaths = [...selectedPaths, path];
      if (batchGameId == null) {
        const it = visibleItemsByPath.get(path);
        batchGameId = it ? gameFor(it) : games[0]?.id ?? null;
      }
    }
  }

  function moveSelected(index: number, delta: -1 | 1) {
    const next = index + delta;
    if (next < 0 || next >= selectedPaths.length) return;
    const copy = [...selectedPaths];
    const tmp = copy[index];
    copy[index] = copy[next];
    copy[next] = tmp;
    selectedPaths = copy;
  }

  function selectGroup(group: MergeGroup) {
    selectedPaths = group.items.map((i) => i.file_path);
    batchGameId = group.suggestedGameId ?? games[0]?.id ?? null;
  }

  async function handleSendSingle(item: RecoverableRecording) {
    busyPath = item.file_path;
    try {
      await onSendSingle(item, gameFor(item));
      selectedPaths = selectedPaths.filter((p) => p !== item.file_path);
    } finally {
      busyPath = null;
    }
  }

  async function handleSendSeparate() {
    merging = true;
    try {
      for (const item of selectedItems) {
        await onSendSingle(item, batchGameId ?? gameFor(item));
      }
      selectedPaths = [];
    } finally {
      merging = false;
    }
  }

  async function handleMerge(paths: string[], gameId: number | null) {
    if (paths.length < 2 || merging) return;
    merging = true;
    try {
      await onMerge(paths, gameId, deleteOriginals);
      selectedPaths = selectedPaths.filter((p) => !paths.includes(p));
    } finally {
      merging = false;
    }
  }
</script>

<div id="disk-videos-section" class="flex flex-col gap-3">
  <div class="flex flex-wrap items-center justify-between gap-2 px-1">
    <button
      type="button"
      onclick={() => (open = !open)}
      class="flex cursor-pointer items-center gap-2.5 text-left"
      aria-expanded={open}
    >
      <HardDrive size={15} style="color: var(--sr-text-muted)" />
      <h2 class="sr-font-display text-sm font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
        Vídeos no disco (não enviados)
      </h2>
      <span
        class="sr-font-mono rounded-full px-2 py-0.5 text-[11px] font-semibold"
        style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
      >
        {items.length}
      </span>
      {#if open}
        <ChevronUp size={15} style="color: var(--sr-text-muted)" />
      {:else}
        <ChevronDown size={15} style="color: var(--sr-text-muted)" />
      {/if}
    </button>

    <button
      type="button"
      disabled={scanning}
      onclick={() => void onRefresh()}
      class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold disabled:opacity-60"
      style="background: var(--sr-surface-high); color: var(--sr-text)"
    >
      <RefreshCw size={12} class={scanning ? 'animate-spin' : ''} />
      {scanning ? 'Procurando…' : 'Atualizar'}
    </button>
  </div>

  {#if open}
    {#if items.length === 0}
      <div
        class="rounded-2xl px-5 py-4 text-xs"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted)"
      >
        Nenhum vídeo pendente encontrado nas pastas do OBS ou SeshReel.
      </div>
    {:else}
      <DiskMergeSuggestions
        groups={mergeGroups}
        {merging}
        onSelectGroup={selectGroup}
        onMergeGroup={handleMerge}
      />

      <DiskMergeSelectionBar
        items={selectedItems}
        {games}
        {batchGameId}
        {deleteOriginals}
        {merging}
        onGameChange={(id) => (batchGameId = id)}
        onDeleteOriginalsChange={(checked) => (deleteOriginals = checked)}
        onMove={moveSelected}
        onClear={() => (selectedPaths = [])}
        onSendSeparate={handleSendSeparate}
        onMerge={() => handleMerge(selectedPaths, batchGameId ?? games[0]?.id ?? null)}
      />

      <div class="flex flex-col gap-2">
        {#each items as item (item.file_path)}
          <div
            class="flex flex-wrap items-center justify-between gap-3 rounded-2xl px-4 py-3"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)"
          >
            <div class="flex min-w-0 flex-1 items-start gap-3">
              <input
                type="checkbox"
                checked={selectedPaths.includes(item.file_path)}
                onchange={() => toggleSelect(item.file_path)}
                aria-label={`Selecionar ${item.file_name}`}
                class="mt-1 cursor-pointer"
              />
              <div class="min-w-0 flex-1">
                <div class="flex flex-wrap items-center gap-2">
                  <span class="sr-font-mono truncate text-xs font-semibold">{item.file_name}</span>
                  {#if item.merge_group_id}
                    <span
                      class="rounded-full px-2 py-0.5 text-[10px] font-semibold"
                      style="background: var(--sr-accent-soft); color: var(--sr-accent)"
                    >
                      Pode unir
                    </span>
                  {/if}
                </div>
                <div class="mt-0.5 flex flex-wrap items-center gap-1.5 text-[11px]" style="color: var(--sr-text-muted)">
                  {#if item.duration_secs != null && item.duration_secs > 0}
                    <span class="sr-font-mono">{formatTimer(Math.round(item.duration_secs))}</span>
                    <span>·</span>
                  {/if}
                  <span class="sr-font-mono">{formatFileSize(item.size_bytes)}</span>
                  <span>·</span>
                  <span>{formatDate(item.modified_at)}</span>
                </div>
              </div>
            </div>

            <div class="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onclick={() => void onOpenVideo(item.file_path)}
                class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-3 py-1.5 text-[11px] font-semibold"
                style="background: var(--sr-surface-high); color: var(--sr-text)"
              >
                <Play size={11} />
                <span>Ver vídeo</span>
              </button>
              {#if games.length > 0}
                <select
                  value={gameFor(item)}
                  onchange={(e) => {
                    itemGames[item.file_path] = Number((e.currentTarget as HTMLSelectElement).value);
                  }}
                  aria-label="App ou jogo do vídeo"
                  class="rounded-full px-3 py-1.5 text-[11px] outline-none"
                  style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
                >
                  {#each games as g}
                    <option value={g.id}>{g.name}</option>
                  {/each}
                </select>
              {/if}
              <button
                type="button"
                disabled={busyPath === item.file_path || merging}
                onclick={() => void handleSendSingle(item)}
                class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-[11px] font-semibold text-white disabled:opacity-60"
                style="background: var(--sr-accent)"
              >
                {busyPath === item.file_path ? 'Enviando…' : 'Enviar pra Fila'}
              </button>
              <button
                type="button"
                onclick={() => onIgnore(item.file_path)}
                class="sr-spring sr-font-display cursor-pointer rounded-full px-3 py-1.5 text-[11px] font-semibold"
                style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
              >
                Ignorar
              </button>
              <ConfirmButton
                label="Apagar"
                confirmLabel="Apagar do disco?"
                danger={true}
                onConfirm={() => onDeleteVideo(item.file_path)}
                class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-3 py-1.5 text-[11px] font-semibold"
                style="background: var(--sr-error-soft); color: var(--sr-error)"
              >
                {#snippet icon()}
                  <Trash2 size={11} />
                {/snippet}
              </ConfirmButton>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  {/if}
</div>
