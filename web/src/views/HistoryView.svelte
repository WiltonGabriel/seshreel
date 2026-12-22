<script lang="ts">
  import { Check, Copy, ExternalLink, Film, FolderOpen, Play, Search } from 'lucide-svelte';
  import { api, formatTimer } from '../lib/api';
  import type { TranslationDict } from '../lib/i18n';
  import type { Episode } from '../lib/types';

  interface Props {
    items: Episode[];
    t: TranslationDict;
  }

  let { items, t }: Props = $props();

  let selectedGame = $state('all');
  let search = $state('');
  let copiedId = $state<string | null>(null);

  const gameNames = $derived(
    Array.from(
      new Set(
        items
          .map((ep) => ep.game_name?.trim())
          .filter((name): name is string => Boolean(name))
      )
    ).sort((a, b) => a.localeCompare(b))
  );

  const filtered = $derived(
    items.filter((ep) => {
      if (selectedGame !== 'all' && (ep.game_name ?? '') !== selectedGame) return false;
      const q = search.trim().toLowerCase();
      if (!q) return true;
      return (
        (ep.title ?? '').toLowerCase().includes(q) ||
        (ep.game_name ?? '').toLowerCase().includes(q) ||
        (ep.memory_summary ?? '').toLowerCase().includes(q)
      );
    })
  );

  async function copyLink(ep: Episode) {
    if (!ep.youtube_video_id) return;
    const url = `https://youtu.be/${ep.youtube_video_id}`;
    await navigator.clipboard?.writeText(url);
    copiedId = ep.id;
    setTimeout(() => {
      if (copiedId === ep.id) copiedId = null;
    }, 1800);
  }
</script>

<section class="anim-float-in flex flex-col gap-6">
  <div class="flex flex-wrap items-center justify-between gap-4">
    <h1 class="sr-font-display text-3xl font-bold tracking-tight">{t.history.title}</h1>

    {#if items.length > 0}
      <div class="flex flex-wrap items-center gap-2">
        {#if gameNames.length > 1}
          <select
            bind:value={selectedGame}
            aria-label="Filtrar por app ou jogo"
            class="rounded-full px-3.5 py-2 text-xs outline-none"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
          >
            <option value="all">Todos ({items.length})</option>
            {#each gameNames as g}
              <option value={g}>{g}</option>
            {/each}
          </select>
        {/if}

        <div
          class="flex min-w-[180px] items-center gap-2 rounded-full px-3.5 py-1.5"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)"
        >
          <Search size={13} style="color: var(--sr-text-muted)" />
          <input
            bind:value={search}
            placeholder="Buscar vídeo…"
            class="w-full bg-transparent text-xs outline-none"
            style="color: var(--sr-text)"
          />
        </div>
      </div>
    {/if}
  </div>

  {#if items.length === 0}
    <div class="sr-card flex items-center gap-3.5 rounded-3xl p-10" style="color: var(--sr-text-muted)">
      <Film size={20} />
      <span class="text-sm">{t.history.empty}</span>
    </div>
  {:else if filtered.length === 0}
    <div class="sr-card rounded-3xl p-8 text-center text-sm" style="color: var(--sr-text-muted)">
      Nenhum vídeo corresponde ao filtro atual.
    </div>
  {:else}
    <div class="grid gap-3 md:grid-cols-2">
      {#each filtered as ep (ep.id)}
        <article class="sr-card flex flex-col justify-between gap-3 rounded-2xl p-5 hover:-translate-y-0.5">
          <div>
            <div class="flex items-start justify-between gap-2">
              <h3 class="sr-font-display truncate text-base font-semibold">
                {ep.title ?? `${ep.game_name ?? 'Episódio'} #${String(ep.episode_number).padStart(2, '0')}`}
              </h3>
              <span class="sr-font-mono shrink-0 text-xs" style="color: var(--sr-text-muted)">
                {formatTimer(ep.duration_secs)}
              </span>
            </div>
            {#if ep.memory_summary}
              <p class="mt-2 text-xs leading-relaxed" style="color: var(--sr-text-muted)">
                {ep.memory_summary}
              </p>
            {/if}
          </div>

          <div class="flex flex-wrap items-center justify-between gap-2 pt-1">
            <div class="flex flex-wrap items-center gap-1.5 text-[10px] font-semibold">
              <span
                class="rounded-full px-2 py-0.5"
                style={ep.destination === 'youtube'
                  ? 'background: var(--sr-accent-soft); color: var(--sr-accent);'
                  : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
              >
                {ep.destination === 'youtube' ? 'YouTube' : 'Local'}
              </span>
              {#if ep.game_name}
                <span class="rounded-full px-2 py-0.5" style="background: var(--sr-surface-high); color: var(--sr-text-muted)">
                  {ep.game_name}
                </span>
              {/if}
            </div>

            <div class="flex flex-wrap items-center gap-1.5">
              {#if !ep.local_file_deleted}
                <button
                  type="button"
                  onclick={() => void api.openEpisodeFile(ep.id, 'final')}
                  class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-semibold"
                  style="background: var(--sr-surface-high); color: var(--sr-text)"
                  title="Abrir vídeo"
                >
                  <Play size={11} />
                  <span>Vídeo</span>
                </button>
                <button
                  type="button"
                  onclick={() => void api.openEpisodeFile(ep.id, 'folder')}
                  class="sr-spring flex h-7 w-7 cursor-pointer items-center justify-center rounded-full"
                  style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
                  aria-label="Abrir pasta"
                  title="Abrir pasta"
                >
                  <FolderOpen size={12} />
                </button>
              {/if}
              {#if ep.youtube_video_id}
                <button
                  type="button"
                  onclick={() => void copyLink(ep)}
                  class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-3 py-1 text-[11px] font-semibold"
                  style="background: var(--sr-surface-high); color: var(--sr-text)"
                >
                  {#if copiedId === ep.id}
                    <Check size={11} style="color: var(--sr-success)" />
                    <span>Copiado</span>
                  {:else}
                    <Copy size={11} />
                    <span>Copiar link</span>
                  {/if}
                </button>
                <a
                  href={`https://youtu.be/${ep.youtube_video_id}`}
                  target="_blank"
                  rel="noreferrer"
                  aria-label="Abrir no YouTube"
                  class="sr-spring flex h-7 w-7 items-center justify-center rounded-full"
                  style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
                >
                  <ExternalLink size={12} />
                </a>
              {/if}
            </div>
          </div>
        </article>
      {/each}
    </div>
  {/if}
</section>
