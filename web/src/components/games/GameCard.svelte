<script lang="ts">
  import type { TranslationDict } from '../../lib/i18n';
  import type { Game, LiveRecordingStatus } from '../../lib/types';
  import ToggleSwitch from '../common/ToggleSwitch.svelte';

  interface Props {
    game: Game;
    selected: boolean;
    recording: LiveRecordingStatus;
    t: TranslationDict;
    onSelect: (id: number) => void;
    onToggleEnabled: (game: Game, next: boolean) => void;
  }

  let { game, selected, recording, t, onSelect, onToggleEnabled }: Props = $props();
</script>

<div
  role="button"
  tabindex="0"
  onclick={() => onSelect(game.id)}
  onkeydown={(e) => e.key === 'Enter' && onSelect(game.id)}
  class="sr-card h-fit cursor-pointer rounded-2xl p-5 hover:-translate-y-0.5"
  style={selected
    ? 'border-color: var(--sr-accent); box-shadow: 0 14px 36px -18px var(--sr-accent-glow);'
    : ''}
>
  <div class="flex items-start justify-between gap-2">
    <div class="min-w-0">
      <h3 class="sr-font-display truncate text-base font-semibold">{game.name}</h3>
      <p class="sr-font-mono mt-0.5 truncate text-xs" style="color: var(--sr-text-muted)">
        {game.executables[0] ?? 'wrapper'}
      </p>
    </div>
    <div
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
      role="presentation"
    >
      <ToggleSwitch
        checked={game.enabled}
        label={game.name}
        onChange={(next) => onToggleEnabled(game, next)}
      />
    </div>
  </div>

  <div class="mt-4 flex flex-wrap items-center gap-2">
    {#if recording.active && recording.game_id === game.id}
      <span
        class="sr-font-display flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px] font-semibold"
        style="background: var(--sr-coral-soft); color: var(--sr-coral)"
      >
        <span class="relative flex h-2 w-2">
          <span class="anim-radar-ping absolute inline-flex h-full w-full rounded-full" style="background: var(--sr-coral)"></span>
          <span class="relative inline-flex h-2 w-2 rounded-full" style="background: var(--sr-coral)"></span>
        </span>
        {t.games.running}
      </span>
    {/if}

    <span
      class="sr-font-display rounded-full px-2.5 py-1 text-[11px] font-semibold"
      style={(game.app_kind ?? 'game') === 'game'
        ? 'background: var(--sr-warning-soft); color: var(--sr-warning);'
        : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
    >
      {(game.app_kind ?? 'game') === 'game' ? 'Jogo' : 'Aplicativo'}
    </span>

    <span
      class="sr-font-mono rounded-full px-2.5 py-1 text-[11px] font-semibold"
      style="background: var(--sr-surface-high); color: var(--sr-text)"
    >
      #{String(game.next_episode_number).padStart(2, '0')}
    </span>

    <span
      class="sr-font-display rounded-full px-2.5 py-1 text-[11px] font-medium"
      style="background: var(--sr-accent-soft); color: var(--sr-text)"
    >
      {game.destination_override === 'youtube'
        ? t.common.youtube
        : game.destination_override === 'local'
          ? t.common.local
          : 'Padrão global'}
    </span>
  </div>
</div>
