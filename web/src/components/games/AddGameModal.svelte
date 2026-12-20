<script lang="ts">
  import { AppWindow, Gamepad2, Radar, Search, X } from 'lucide-svelte';
  import { api } from '../../lib/api';
  import type { TranslationDict } from '../../lib/i18n';
  import type { AppKind, AppMode, DestinationMode, GameInput, RunningProcessCandidate } from '../../lib/types';
  import ToggleSwitch from '../common/ToggleSwitch.svelte';
  import SteamLaunchHint from './SteamLaunchHint.svelte';

  interface Props {
    open: boolean;
    appMode?: AppMode;
    t: TranslationDict;
    onClose: () => void;
    onCreated: () => void;
  }

  let { open, appMode = 'obs', t, onClose, onCreated }: Props = $props();

  let dialogEl = $state<HTMLDialogElement | null>(null);
  let name = $state('');
  let appKind = $state<AppKind>('game');
  let executable = $state('');
  let destination = $state<DestinationMode | ''>('');
  let autoPlaylist = $state(true);
  let prompt = $state('');
  let startDelay = $state('');
  let matchCmdline = $state(true);
  let saving = $state(false);
  let error = $state<string | null>(null);
  let showPicker = $state(false);
  let processes = $state<RunningProcessCandidate[]>([]);
  let loadingProcs = $state(false);
  let procSearch = $state('');

  $effect(() => {
    if (!dialogEl) return;
    if (open && !dialogEl.open) {
      name = '';
      executable = '';
      prompt = '';
      startDelay = '';
      showPicker = false;
      procSearch = '';
      error = null;
      autoPlaylist = true;
      destination = '';
      appKind = appMode === 'creator' ? 'app' : 'game';
      dialogEl.showModal();
    } else if (!open && dialogEl.open) {
      dialogEl.close();
    }
  });

  async function togglePicker() {
    showPicker = !showPicker;
    if (showPicker) {
      loadingProcs = true;
      try {
        processes = await api.runningProcesses();
      } catch {
        processes = [];
      } finally {
        loadingProcs = false;
      }
    }
  }

  const filteredProcs = $derived(
    processes
      .filter((p) => {
        const q = procSearch.trim().toLowerCase();
        if (!q) return true;
        return (
          p.executable.toLowerCase().includes(q) ||
          p.name.toLowerCase().includes(q)
        );
      })
      .slice(0, 12)
  );

  function pickProcess(p: RunningProcessCandidate) {
    executable = p.executable;
    if (!name.trim()) {
      name = p.executable.replace(/\.exe$/i, '');
    }
    showPicker = false;
  }

  async function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    error = null;
    if (!name.trim()) {
      error = 'Informe o nome do jogo ou aplicativo.';
      return;
    }
    saving = true;
    try {
      const input: GameInput = {
        name: name.trim(),
        app_kind: appKind,
        executables: executable
          .split(',')
          .map((s) => s.trim())
          .filter(Boolean),
        match_cmdline: matchCmdline,
        enabled: true,
        destination_override: destination ? destination : null,
        auto_playlist: autoPlaylist,
        next_episode_number: 1,
        custom_ai_prompt: prompt.trim() || null,
        local_folder_name: null,
        start_delay_secs_override: startDelay.trim() === '' ? null : Math.max(0, Math.round(Number(startDelay) || 0))
      };
      await api.createGame(input);
      name = '';
      executable = '';
      prompt = '';
      startDelay = '';
      autoPlaylist = true;
      showPicker = false;
      onCreated();
      onClose();
    } catch (err) {
      error = err instanceof Error ? err.message : 'Error';
    } finally {
      saving = false;
    }
  }
</script>

<dialog
  bind:this={dialogEl}
  class="sr-dialog m-auto"
  onclose={onClose}
  onclick={(e) => {
    if (e.target === dialogEl) onClose();
  }}
>
  <form onsubmit={handleSubmit} class="flex flex-col gap-4 p-6">
    <div class="flex items-center justify-between">
      <h2 class="sr-font-display text-lg font-semibold">{t.common.add}</h2>
      <button
        type="button"
        onclick={onClose}
        class="sr-spring flex h-8 w-8 cursor-pointer items-center justify-center rounded-full"
        style="background: var(--sr-surface); color: var(--sr-text-muted)"
        aria-label={t.common.close}
      >
        <X size={16} />
      </button>
    </div>

    <div class="grid gap-3.5">
      <div class="grid grid-cols-2 gap-2">
        <button
          type="button"
          onclick={() => (appKind = 'game')}
          class="sr-spring sr-font-display flex cursor-pointer items-center justify-center gap-2 rounded-xl px-3 py-2.5 text-xs font-semibold"
          style={appKind === 'game'
            ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent); color: var(--sr-text)'
            : 'background: var(--sr-surface); border: 1px solid var(--sr-border); color: var(--sr-text-muted)'}
        >
          <Gamepad2 size={14} />
          Jogo
        </button>
        <button
          type="button"
          onclick={() => (appKind = 'app')}
          class="sr-spring sr-font-display flex cursor-pointer items-center justify-center gap-2 rounded-xl px-3 py-2.5 text-xs font-semibold"
          style={appKind === 'app'
            ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent); color: var(--sr-text)'
            : 'background: var(--sr-surface); border: 1px solid var(--sr-border); color: var(--sr-text-muted)'}
        >
          <AppWindow size={14} />
          Aplicativo
        </button>
      </div>

      <label class="grid gap-1.5 text-xs font-medium" style="color: var(--sr-text-muted)">
        <span class="sr-font-display">{t.games.name}</span>
        <input
          bind:value={name}
          placeholder={appKind === 'game' ? 'Ex.: Elden Ring ou Project: Doors' : appMode === 'creator' ? 'Ex.: Obras na Cidade' : 'Ex.: Blender, OBS, VS Code'}
          class="rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>

      {#if appMode !== 'creator'}
        <div class="grid gap-1.5">
          <div class="flex items-center justify-between">
            <span class="sr-font-display text-xs font-medium" style="color: var(--sr-text-muted)">{t.games.executable}</span>
            <button
              type="button"
              onclick={togglePicker}
              class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold"
              style={showPicker
                ? 'background: var(--sr-accent-soft); color: var(--sr-accent);'
                : 'background: var(--sr-surface); color: var(--sr-text-muted);'}
            >
              <Radar size={12} />
              <span>{t.games.detectOpen}</span>
            </button>
          </div>
          <input
            bind:value={executable}
            placeholder={appKind === 'game' ? 'Ex.: EldenRing.exe ou Hades2.exe' : 'Ex.: blender.exe ou obs'}
            class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
            style="background: var(--sr-surface); border: 1px solid var(--sr-border); color: var(--sr-text)"
          />
        </div>

        {#if showPicker}
          <div class="grid gap-2 rounded-2xl p-3" style="background: var(--sr-surface); border: 1px solid var(--sr-border)">
            <div class="flex items-center gap-2 rounded-xl px-3 py-1.5" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
              <Search size={13} style="color: var(--sr-text-muted)" />
              <input
                bind:value={procSearch}
                placeholder={t.games.filterOpen}
                class="w-full bg-transparent text-xs outline-none"
                style="color: var(--sr-text)"
              />
            </div>
            {#if loadingProcs}
              <p class="px-1 py-2 text-xs" style="color: var(--sr-text-muted)">{t.games.searching}</p>
            {:else if filteredProcs.length === 0}
              <p class="px-1 py-2 text-xs" style="color: var(--sr-text-muted)">{t.games.noneOpen}</p>
            {:else}
              <div class="sr-scroll flex max-h-28 flex-wrap gap-1.5 overflow-y-auto pr-1">
                {#each filteredProcs as proc}
                  <button
                    type="button"
                    onclick={() => pickProcess(proc)}
                    class="sr-spring sr-font-mono cursor-pointer rounded-full px-2.5 py-1 text-[11px]"
                    style="background: var(--sr-surface-high); color: var(--sr-text)"
                  >
                    {proc.executable}
                  </button>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
      {/if}

      <label class="grid gap-1.5 text-xs font-medium" style="color: var(--sr-text-muted)">
        <span class="sr-font-display">{t.games.destination}</span>
        <select
          bind:value={destination}
          class="rounded-xl px-3.5 py-2.5 text-xs font-semibold outline-none"
          style="background: var(--sr-surface); border: 1px solid var(--sr-border); color: var(--sr-text)"
        >
          <option value="">Padrão global (recomendado)</option>
          <option value="youtube">{t.common.youtube}</option>
          <option value="local">{t.common.local}</option>
        </select>
      </label>

      {#if destination !== 'local'}
        <div class="flex items-center justify-between rounded-xl px-3.5 py-2.5" style="background: var(--sr-surface); border: 1px solid var(--sr-border)">
          <span class="text-xs font-medium">{t.games.autoPlaylist}</span>
          <ToggleSwitch
            checked={autoPlaylist}
            label={t.games.autoPlaylist}
            onChange={(v) => (autoPlaylist = v)}
          />
        </div>
      {/if}

      <label class="grid gap-1.5 text-xs font-medium" style="color: var(--sr-text-muted)">
        <span class="sr-font-display">{t.games.prompt}</span>
        <textarea
          bind:value={prompt}
          rows="2"
          placeholder={t.games.promptPlaceholder}
          class="rounded-xl px-3.5 py-2 text-sm outline-none"
          style="background: var(--sr-surface); border: 1px solid var(--sr-border); color: var(--sr-text)"
        ></textarea>
      </label>

      {#if appMode !== 'creator'}
        <label class="grid gap-1.5 text-xs font-medium" style="color: var(--sr-text-muted)">
          <span class="sr-font-display">Atraso antes de gravar (s)</span>
          <input
            type="number"
            min="0"
            max="600"
            bind:value={startDelay}
            placeholder="Padrão global"
            class="sr-font-mono rounded-xl px-3.5 py-2 text-sm outline-none"
            style="background: var(--sr-surface); border: 1px solid var(--sr-border); color: var(--sr-text)"
          />
        </label>
      {/if}

      {#if appMode !== 'creator'}
        <SteamLaunchHint {name} {appKind} />
      {/if}
    </div>

    {#if error}
      <p class="rounded-xl px-3 py-2 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
        {error}
      </p>
    {/if}

    <div class="flex justify-end gap-2">
      <button
        type="button"
        onclick={onClose}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-4 py-2 text-xs font-semibold"
        style="background: var(--sr-surface); color: var(--sr-text-muted)"
      >
        {t.common.cancel}
      </button>
      <button
        type="submit"
        disabled={saving}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2 text-xs font-semibold text-white"
        style="background: var(--sr-accent)"
      >
        {saving ? t.common.saving : t.common.save}
      </button>
    </div>
  </form>
</dialog>
