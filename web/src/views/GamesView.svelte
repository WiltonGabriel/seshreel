<script lang="ts">
  import { AppWindow, FolderOpen, Gamepad2, Plus, Trash2 } from 'lucide-svelte';
  import { api } from '../lib/api';
  import type { TranslationDict } from '../lib/i18n';
  import type {
    AppKind,
    AppMode,
    DestinationMode,
    EditingPreset,
    Episode,
    Game,
    LiveRecordingStatus,
    ThumbnailStyle,
    YoutubePrivacy
  } from '../lib/types';
  import ToggleSwitch from '../components/common/ToggleSwitch.svelte';
  import AddGameModal from '../components/games/AddGameModal.svelte';
  import SteamLaunchHint from '../components/games/SteamLaunchHint.svelte';

  interface Props {
    games: Game[];
    recording: LiveRecordingStatus;
    appMode?: AppMode;
    t: TranslationDict;
    onRefresh: () => void;
  }

  let { games, recording, appMode = 'obs', t, onRefresh }: Props = $props();

  let selectedId = $state<number | null>(null);
  let loadedGameId = $state<number | null>(null);
  let addOpen = $state(false);
  let saving = $state(false);
  let confirmDelete = $state(false);
  let notice = $state<string | null>(null);
  let error = $state<string | null>(null);
  let lastMemory = $state<Episode | null>(null);

  let editName = $state('');
  let editKind = $state<AppKind>('game');
  let editExe = $state('');
  let editDest = $state<DestinationMode | ''>('');
  let editAutoPlaylist = $state(true);
  let editEp = $state(1);
  let editPrompt = $state('');
  let editPresetOv = $state<string>('');
  let editThumbOv = $state<string>('');
  let editPrivacyOv = $state<string>('');
  let editStartDelay = $state('');

  const pageTitle = $derived(appMode === 'creator' ? 'Projetos' : t.games.title);

  const selected = $derived(games.find((g) => g.id === selectedId) ?? games[0] ?? null);

  function loadFormFromGame(g: Game) {
    loadedGameId = g.id;
    selectedId = g.id;
    confirmDelete = false;
    error = null;
    editName = g.name;
    editKind = g.app_kind ?? 'game';
    editExe = g.executables.join(', ');
    editDest = g.destination_override ?? '';
    editAutoPlaylist = g.auto_playlist ?? true;
    editEp = g.next_episode_number;
    editPrompt = g.custom_ai_prompt ?? '';
    editPresetOv = g.editing_preset_override ?? '';
    editThumbOv = g.thumbnail_style_override ?? '';
    editPrivacyOv = g.youtube_privacy_override ?? '';
    editStartDelay =
      g.start_delay_secs_override != null ? String(g.start_delay_secs_override) : '';
  }

  $effect(() => {
    if (!selected) {
      loadedGameId = null;
      lastMemory = null;
      return;
    }
    if (selected.id !== loadedGameId) {
      loadFormFromGame(selected);
    }
    let cancelled = false;
    void api
      .gameMemory(selected.id)
      .then((ep) => {
        if (!cancelled) lastMemory = ep;
      })
      .catch(() => {
        if (!cancelled) lastMemory = null;
      });
    return () => {
      cancelled = true;
    };
  });

  async function openFolder() {
    if (!selected) return;
    try {
      await api.openGameFolder(selected.id);
    } catch {
      // ignore if headless
    }
  }

  async function toggleEnabled(game: Game, next: boolean) {
    error = null;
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
      error = e instanceof Error ? e.message : 'Erro ao atualizar status.';
    }
  }

  async function saveSelected() {
    if (!selected) return;
    if (!editName.trim()) {
      error = 'Informe o nome do jogo ou aplicativo.';
      return;
    }
    saving = true;
    notice = null;
    error = null;
    try {
      await api.updateGame(selected.id, {
        name: editName.trim(),
        app_kind: editKind,
        executables: editExe
          .split(',')
          .map((s) => s.trim())
          .filter(Boolean),
        match_cmdline: selected.match_cmdline,
        enabled: selected.enabled,
        destination_override: editDest ? editDest : null,
        auto_playlist: editAutoPlaylist,
        next_episode_number: Math.max(1, Number(editEp) || 1),
        custom_ai_prompt: editPrompt.trim() || null,
        local_folder_name: selected.local_folder_name,
        editing_preset_override: editPresetOv ? (editPresetOv as EditingPreset) : null,
        thumbnail_style_override: editThumbOv ? (editThumbOv as ThumbnailStyle) : null,
        youtube_privacy_override: editPrivacyOv ? (editPrivacyOv as YoutubePrivacy) : null,
        start_delay_secs_override:
          editStartDelay.trim() === ''
            ? null
            : Math.max(0, Math.round(Number(editStartDelay) || 0))
      });
      notice = t.common.saved;
      onRefresh();
      setTimeout(() => (notice = null), 1800);
    } catch (e) {
      error = e instanceof Error ? e.message : 'Erro ao salvar alterações.';
    } finally {
      saving = false;
    }
  }

  async function deleteSelected() {
    if (!selected) return;
    if (!confirmDelete) {
      confirmDelete = true;
      setTimeout(() => (confirmDelete = false), 4000);
      return;
    }
    error = null;
    try {
      await api.deleteGame(selected.id);
      selectedId = null;
      loadedGameId = null;
      confirmDelete = false;
      onRefresh();
    } catch (e) {
      error = e instanceof Error ? e.message : 'Erro ao excluir.';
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
    <!-- items-start prevents cards from stretching to match the right edit panel height -->
    <div class="grid items-start gap-6 lg:grid-cols-[1.25fr_1fr]">
      <!-- Compact tactile card grid -->
      <div class="grid content-start items-start gap-3 sm:grid-cols-2">
        {#each games as game (game.id)}
          <div
            role="button"
            tabindex="0"
            onclick={() => (selectedId = game.id)}
            onkeydown={(e) => e.key === 'Enter' && (selectedId = game.id)}
            class="sr-card h-fit cursor-pointer rounded-2xl p-5 hover:-translate-y-0.5"
            style={selected?.id === game.id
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
                  onChange={(next) => toggleEnabled(game, next)}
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
        {/each}
      </div>

      <!-- Floating Detail Inspector -->
      {#if selected}
        <aside class="sr-glass flex flex-col gap-4 rounded-3xl p-6">
          <div class="flex items-center justify-between">
            <h2 class="sr-font-display text-lg font-semibold">{selected.name}</h2>
            <button
              type="button"
              onclick={deleteSelected}
              class="sr-spring flex h-8 w-8 cursor-pointer items-center justify-center rounded-full"
              style="background: var(--sr-error-soft); color: var(--sr-error)"
              title={t.common.delete}
            >
              <Trash2 size={14} />
            </button>
          </div>

          <div class="grid grid-cols-2 gap-2">
            <button
              type="button"
              onclick={() => (editKind = 'game')}
              class="sr-spring sr-font-display flex cursor-pointer items-center justify-center gap-2 rounded-xl px-3 py-2 text-xs font-semibold"
              style={editKind === 'game'
                ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent); color: var(--sr-text)'
                : 'background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted)'}
            >
              <Gamepad2 size={14} />
              Jogo
            </button>
            <button
              type="button"
              onclick={() => (editKind = 'app')}
              class="sr-spring sr-font-display flex cursor-pointer items-center justify-center gap-2 rounded-xl px-3 py-2 text-xs font-semibold"
              style={editKind === 'app'
                ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent); color: var(--sr-text)'
                : 'background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted)'}
            >
              <AppWindow size={14} />
              Aplicativo
            </button>
          </div>

          <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
            <span class="sr-font-display font-semibold">{t.games.name}</span>
            <input
              bind:value={editName}
              class="rounded-xl px-3.5 py-2.5 text-sm outline-none"
              style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
            />
          </label>

          {#if appMode !== 'creator'}
            <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
              <span class="sr-font-display font-semibold">{t.games.executable}</span>
              <input
                bind:value={editExe}
                class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
                style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
              />
            </label>

            <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
              <span class="sr-font-display font-semibold">Atraso antes de gravar (s)</span>
              <input
                type="number"
                min="0"
                max="600"
                bind:value={editStartDelay}
                placeholder="Padrão global"
                class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
                style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
              />
              <span class="text-[11px]">Deixe vazio para usar o valor global de Ajustes &gt; Gravação.</span>
            </label>
          {/if}

          <div class="grid grid-cols-2 gap-3">
            <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
              <span class="sr-font-display font-semibold">{t.games.destination}</span>
              <select
                bind:value={editDest}
                class="rounded-xl px-3 py-2.5 text-sm outline-none"
                style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
              >
                <option value="">Padrão global</option>
                <option value="youtube">{t.common.youtube}</option>
                <option value="local">{t.common.local}</option>
              </select>
            </label>

            <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
              <span class="sr-font-display font-semibold">{t.games.episode}</span>
              <input
                type="number"
                min="1"
                bind:value={editEp}
                class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
                style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
              />
            </label>
          </div>

          <div class="grid grid-cols-2 gap-3">
            <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
              <span class="sr-font-display font-semibold">Edição</span>
              <select
                bind:value={editPresetOv}
                class="rounded-xl px-3 py-2 text-xs outline-none"
                style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
              >
                <option value="">Padrão global</option>
                <option value="none">Nenhuma</option>
                <option value="basic">Básica</option>
                <option value="polished">Polida</option>
                <option value="ai_directed">IA</option>
              </select>
            </label>

            <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
              <span class="sr-font-display font-semibold">Capa</span>
              <select
                bind:value={editThumbOv}
                class="rounded-xl px-3 py-2 text-xs outline-none"
                style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
              >
                <option value="">Padrão global</option>
                <option value="clean">Limpa</option>
                <option value="episode">Episódio #NN</option>
                <option value="editorial">Editorial</option>
                <option value="ai_generated">IA (Gemini)</option>
              </select>
            </label>
          </div>

          {#if editDest !== 'local'}
            <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
              <span class="sr-font-display font-semibold">Privacidade YouTube</span>
              <select
                bind:value={editPrivacyOv}
                class="rounded-xl px-3 py-2 text-xs outline-none"
                style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
              >
                <option value="">Padrão global</option>
                <option value="private">Privado</option>
                <option value="unlisted">Não listado</option>
              </select>
            </label>
          {/if}

          {#if editDest !== 'local'}
            <div class="flex items-center justify-between rounded-xl px-3.5 py-2.5" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
              <span class="text-xs font-medium">{t.games.autoPlaylist}</span>
              <ToggleSwitch
                checked={editAutoPlaylist}
                label={t.games.autoPlaylist}
                onChange={(v) => (editAutoPlaylist = v)}
              />
            </div>
          {/if}

          <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
            <span class="sr-font-display font-semibold">{t.games.prompt}</span>
            <textarea
              bind:value={editPrompt}
              rows="2"
              placeholder={t.games.promptPlaceholder}
              class="rounded-xl px-3.5 py-2 text-sm outline-none"
              style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
            ></textarea>
          </label>

          {#if appMode !== 'creator'}
            <SteamLaunchHint name={editName || selected.name} appKind={editKind} />
          {/if}

          {#if lastMemory}
            <div class="rounded-xl px-3.5 py-2.5 text-xs" style="background: var(--sr-surface-low); color: var(--sr-text-muted)">
              <span class="sr-font-display font-semibold" style="color: var(--sr-text)">{t.games.lastMemory}:</span>
              {lastMemory.memory_summary ?? lastMemory.title ?? `#${String(lastMemory.episode_number).padStart(2, '0')}`}
            </div>
          {/if}

          <div class="flex items-center justify-between gap-3 pt-1">
            <button
              type="button"
              onclick={openFolder}
              class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-2 text-xs font-semibold"
              style="background: var(--sr-surface-high); color: var(--sr-text)"
            >
              <FolderOpen size={13} />
              <span>{t.games.openFolder}</span>
            </button>

            <div class="flex items-center gap-3">
              {#if error}
                <span class="sr-font-display text-xs font-semibold" style="color: var(--sr-error)">
                  {error}
                </span>
              {/if}
              {#if notice}
                <span class="sr-font-display text-xs font-semibold" style="color: var(--sr-success)">
                  {notice}
                </span>
              {/if}
              <button
                type="button"
                onclick={saveSelected}
                disabled={saving}
                class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2 text-xs font-semibold text-white"
                style="background: var(--sr-accent)"
              >
                {saving ? t.common.saving : t.common.save}
              </button>
            </div>
          </div>
        </aside>
      {/if}
    </div>
  {/if}
</section>

<AddGameModal open={addOpen} {appMode} {t} onClose={() => (addOpen = false)} onCreated={onRefresh} />
