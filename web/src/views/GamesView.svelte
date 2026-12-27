<script lang="ts">
  import { Plus } from 'lucide-svelte';
  import { api } from '../lib/api';
  import type { TranslationDict } from '../lib/i18n';
  import type { AppMode, Game, LiveRecordingStatus } from '../lib/types';
  import AddGameModal from '../components/games/AddGameModal.svelte';
  import GameCard from '../components/games/GameCard.svelte';
  import GameDetailInspector from '../components/games/GameDetailInspector.svelte';

  interface Props {
    games: Game[];
    recording: LiveRecordingStatus;
    appMode?: AppMode;
    t: TranslationDict;
    onRefresh: () => void;
  }

  let { games, recording, appMode = 'obs', t, onRefresh }: Props = $props();

  let selectedId = $state<number | null>(null);
  let addOpen = $state(false);
  let toggleError = $state<string | null>(null);

  const pageTitle = $derived(appMode === 'creator' ? 'Projetos' : t.games.title);
  const selected = $derived(games.find((g) => g.id === selectedId) ?? games[0] ?? null);

  async function toggleEnabled(game: Game, next: boolean) {
    toggleError = null;
    try {
      await api.updateGame(game.id, {
        name: game.name,
        app_kind: game.app_kind ?? 'game',
        executables: game.executables,
        match_cmdline: game.match_cmdline,
        enabled: next,
        destination_override: game.destination_override,
        auto_playlist: game.auto_playlist ?? true,
        next_episode_number: game.next_episode_number,
        custom_ai_prompt: game.custom_ai_prompt,
        local_folder_name: game.local_folder_name,
        editing_preset_override: game.editing_preset_override ?? null,
        thumbnail_style_override: game.thumbnail_style_override ?? null,
        youtube_privacy_override: game.youtube_privacy_override ?? null,
        start_delay_secs_override: game.start_delay_secs_override ?? null
      });
      onRefresh();
    } catch (e) {
      toggleError = e instanceof Error ? e.message : 'Erro ao atualizar status.';
    }
  }
</script>

<section class="anim-float-in flex flex-col gap-6">
  <div class="flex items-center justify-between">
    <h1 class="sr-font-display text-3xl font-bold tracking-tight">{pageTitle}</h1>
    <button
      type="button"
      onclick={() => (addOpen = true)}
      class="sr-spring sr-font-display flex cursor-pointer items-center gap-2 rounded-full px-5 py-2.5 text-sm font-semibold text-white hover:-translate-y-0.5"
      style="background: var(--sr-accent); box-shadow: 0 10px 24px -8px var(--sr-accent-glow);"
    >
      <Plus size={16} />
      <span>{t.common.add}</span>
    </button>
  </div>

  {#if toggleError}
    <div class="rounded-2xl px-4 py-2.5 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
      {toggleError}
    </div>
  {/if}

  {#if games.length === 0}
    <div class="sr-card flex flex-col items-center justify-center gap-3 rounded-3xl p-14 text-center">
      <p class="sr-font-display text-lg font-semibold">{t.games.emptyTitle}</p>
      <p class="text-sm" style="color: var(--sr-text-muted)">
        {t.games.emptyDesc}
      </p>
      <button
        type="button"
        onclick={() => (addOpen = true)}
        class="sr-spring sr-font-display mt-2 cursor-pointer rounded-full px-5 py-2.5 text-xs font-semibold text-white"
        style="background: var(--sr-accent)"
      >
        {t.common.add}
      </button>
    </div>
  {:else}
    <div class="grid items-start gap-6 lg:grid-cols-[1.25fr_1fr]">
      <div class="grid content-start items-start gap-3 sm:grid-cols-2">
        {#each games as game (game.id)}
          <GameCard
            {game}
            selected={selected?.id === game.id}
            {recording}
            {t}
            onSelect={(id) => (selectedId = id)}
            onToggleEnabled={toggleEnabled}
          />
        {/each}
      </div>

      {#if selected}
        <GameDetailInspector
          {selected}
          {appMode}
          {t}
          {onRefresh}
          onDeleted={() => (selectedId = null)}
        />
      {/if}
    </div>
  {/if}
</section>

<AddGameModal open={addOpen} {appMode} {t} onClose={() => (addOpen = false)} onCreated={onRefresh} />
