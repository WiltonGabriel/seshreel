<script lang="ts">
  import { Film } from 'lucide-svelte';
  import { formatTimer } from '../lib/api';
  import type { TranslationDict } from '../lib/i18n';
  import type { Episode } from '../lib/types';

  interface Props {
    items: Episode[];
    t: TranslationDict;
  }

  let { items, t }: Props = $props();
</script>

<section class="anim-float-in flex flex-col gap-6">
  <h1 class="sr-font-display text-3xl font-bold tracking-tight">{t.history.title}</h1>

  {#if items.length === 0}
    <div class="sr-card flex items-center gap-3.5 rounded-3xl p-10" style="color: var(--sr-text-muted)">
      <Film size={20} />
      <span class="text-sm">{t.history.empty}</span>
    </div>
  {:else}
    <div class="grid gap-3 md:grid-cols-2">
      {#each items as ep (ep.id)}
        <article class="sr-card rounded-2xl p-5 hover:-translate-y-0.5">
          <div class="flex items-center justify-between gap-2">
            <h3 class="sr-font-display truncate text-base font-semibold">
              {ep.title ?? `${ep.game_name ?? 'Episódio'} #${String(ep.episode_number).padStart(2, '0')}`}
            </h3>
            <span class="sr-font-mono text-xs" style="color: var(--sr-text-muted)">
              {formatTimer(ep.duration_secs)}
            </span>
          </div>
          {#if ep.memory_summary}
            <p class="mt-2 text-xs leading-relaxed" style="color: var(--sr-text-muted)">
              {ep.memory_summary}
            </p>
          {/if}
        </article>
      {/each}
    </div>
  {/if}
</section>
