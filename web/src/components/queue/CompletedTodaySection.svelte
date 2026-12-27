<script lang="ts">
  import { Check, CheckCircle2, ChevronDown, ChevronUp, Copy, ExternalLink, Film, FolderOpen, Play } from 'lucide-svelte';
  import { api, formatTimer } from '../../lib/api';
  import type { TranslationDict } from '../../lib/i18n';
  import type { Episode } from '../../lib/types';

  interface Props {
    items: Episode[];
    t: TranslationDict;
    showAfkSummary?: boolean;
  }

  let { items, t, showAfkSummary = true }: Props = $props();

  function formatAfkRemoved(secs: number): string {
    const m = Math.floor(secs / 60);
    const s = secs % 60;
    return m > 0 ? `${m}m${String(s).padStart(2, '0')}s` : `${s}s`;
  }
  let open = $state(true);
  let copiedId = $state<string | null>(null);

  function formatCompletedTime(iso: string | null): string {
    if (!iso) return '';
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return '';
    return d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
  }

  async function copyLink(ep: Episode) {
    if (!ep.youtube_video_id) return;
    await navigator.clipboard?.writeText(`https://youtu.be/${ep.youtube_video_id}`);
    copiedId = ep.id;
    setTimeout(() => {
      if (copiedId === ep.id) copiedId = null;
    }, 1800);
  }
</script>

<div class="flex flex-col gap-3">
  <button
    type="button"
    onclick={() => (open = !open)}
    class="flex w-full cursor-pointer flex-wrap items-center justify-between gap-2 px-1 text-left"
    aria-expanded={open}
  >
    <div class="flex items-center gap-2.5">
      <CheckCircle2 size={15} style="color: var(--sr-success)" />
      <h2 class="sr-font-display text-sm font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
        {t.queue.completedToday}
      </h2>
      <span
        class="sr-font-mono rounded-full px-2 py-0.5 text-[11px] font-semibold"
        style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
      >
        {items.length}
      </span>
    </div>
    <div class="flex items-center gap-2 text-[11px]" style="color: var(--sr-text-muted)">
      <span class="hidden sm:inline">{t.queue.completedTodayHint}</span>
      {#if open}
        <ChevronUp size={15} />
      {:else}
        <ChevronDown size={15} />
      {/if}
    </div>
  </button>

  {#if open}
    {#if items.length === 0}
      <div
        class="rounded-2xl px-5 py-4 text-xs"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted)"
      >
        {t.queue.completedTodayEmpty}
      </div>
    {:else}
      <div class="grid gap-3 md:grid-cols-2">
        {#each items as ep (ep.id)}
          <article class="sr-card flex flex-col justify-between gap-3 rounded-2xl p-4">
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0">
                <div class="flex items-center gap-2">
                  <span class="sr-font-display truncate text-sm font-semibold">
                    {ep.title ?? ep.game_name ?? 'Episódio'}
                  </span>
                  <span
                    class="sr-font-mono shrink-0 rounded-full px-2 py-0.5 text-[10px]"
                    style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
                  >
                    #{String(ep.episode_number).padStart(2, '0')}
                  </span>
                </div>
                <div class="mt-1 flex flex-wrap items-center gap-2 text-[11px]" style="color: var(--sr-text-muted)">
                  <span
                    class="rounded-full px-2 py-0.5 text-[10px] font-semibold"
                    style={ep.destination === 'youtube'
                      ? 'background: var(--sr-accent-soft); color: var(--sr-accent);'
                      : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
                  >
                    {ep.destination === 'youtube' ? 'YouTube' : 'Local'}
                  </span>
                  {#if ep.completed_at}
                    <span class="sr-font-mono">{formatCompletedTime(ep.completed_at)}</span>
                  {/if}
                  {#if ep.duration_secs > 0}
                    <span>·</span>
                    <span class="sr-font-mono">{formatTimer(ep.duration_secs)}</span>
                  {/if}
                  {#if showAfkSummary && (ep.processing_overrides?.afk_cuts_count ?? 0) > 0 && (ep.processing_overrides?.afk_removed_secs ?? 0) > 0}
                    <span
                      class="rounded-full px-2 py-0.5 text-[10px] font-semibold"
                      style="background: var(--sr-success-soft); color: var(--sr-success)"
                    >
                      -{formatAfkRemoved(ep.processing_overrides?.afk_removed_secs ?? 0)} AFK
                    </span>
                  {/if}
                </div>
              </div>
              <span
                class="sr-font-display flex shrink-0 items-center gap-1 rounded-full px-2.5 py-0.5 text-[10px] font-semibold"
                style="background: var(--sr-success-soft); color: var(--sr-success)"
              >
                <CheckCircle2 size={11} />
                {t.queue.done}
              </span>
            </div>

            <div class="flex flex-wrap items-center justify-end gap-1.5">
              {#if !ep.local_file_deleted}
                <button
                  type="button"
                  onclick={() => void api.openEpisodeFile(ep.id, 'final')}
                  class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-semibold"
                  style="background: var(--sr-surface-high); color: var(--sr-text)"
                >
                  <Play size={11} />
                  <span>Ver vídeo</span>
                </button>
                {#if ep.final_file_path && ep.final_file_path !== ep.source_file_path}
                  <button
                    type="button"
                    onclick={() => void api.openEpisodeFile(ep.id, 'source')}
                    class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-semibold"
                    style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
                  >
                    <Film size={11} />
                    <span>Bruto</span>
                  </button>
                {/if}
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
          </article>
        {/each}
      </div>
    {/if}
  {/if}
</div>
