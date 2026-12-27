<script lang="ts">
  import { RotateCcw } from 'lucide-svelte';
  import { api } from '../../../lib/api';
  import type { ResolvedLang } from '../../../lib/i18n';
  import type { AppConfig, AudioDeviceInfo } from '../../../lib/types';
  import ToggleSwitch from '../../common/ToggleSwitch.svelte';

  interface Props {
    draft: AppConfig;
    resolvedLang: ResolvedLang;
  }

  let { draft = $bindable(), resolvedLang }: Props = $props();

  let audioDevices = $state<AudioDeviceInfo[]>([]);
  let loadingAudioDevices = $state(false);
  let audioDevicesLoadedOnce = $state(false);

  const obsCurrentMicLabel = $derived.by(() => {
    const cur = audioDevices.find((d) => d.is_obs_current);
    if (!cur) return null;
    if (cur.is_default) {
      return resolvedLang === 'en' ? 'System default' : 'Padrão do sistema';
    }
    return cur.label;
  });

  async function refreshAudioDevices() {
    loadingAudioDevices = true;
    try {
      audioDevices = await api.listAudioDevices();
    } catch {
      audioDevices = [{ id: 'default', label: 'default', is_default: true }];
    } finally {
      loadingAudioDevices = false;
      audioDevicesLoadedOnce = true;
    }
  }

  $effect(() => {
    if (!audioDevicesLoadedOnce && !loadingAudioDevices) {
      void refreshAudioDevices();
    }
  });
</script>

<div class="flex flex-col gap-3 rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
  <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
    {resolvedLang === 'en' ? 'Audio' : 'Áudio'}
  </span>

  <div class="grid grid-cols-2 gap-2">
    <button
      type="button"
      onclick={() => (draft.obs.audio_mode = 'game_only')}
      class="sr-spring sr-font-display cursor-pointer rounded-xl px-4 py-2.5 text-xs font-semibold"
      style={draft.obs.audio_mode !== 'desktop'
        ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent); color: var(--sr-text);'
        : 'background: var(--sr-surface-high); border: 1px solid transparent; color: var(--sr-text-muted);'}
    >
      {resolvedLang === 'en' ? 'Game only' : 'Só o jogo'}
    </button>
    <button
      type="button"
      onclick={() => (draft.obs.audio_mode = 'desktop')}
      class="sr-spring sr-font-display cursor-pointer rounded-xl px-4 py-2.5 text-xs font-semibold"
      style={draft.obs.audio_mode === 'desktop'
        ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent); color: var(--sr-text);'
        : 'background: var(--sr-surface-high); border: 1px solid transparent; color: var(--sr-text-muted);'}
    >
      {resolvedLang === 'en' ? 'Full system' : 'Sistema inteiro'}
    </button>
  </div>

  {#if draft.obs.audio_mode !== 'desktop'}
    <div class="flex items-center justify-between gap-3 rounded-xl px-3.5 py-2.5" style="background: var(--sr-surface-high)">
      <div class="min-w-0">
        <span class="block text-xs font-medium">Permitir fallback para áudio do desktop</span>
        <span class="block text-[10px]" style="color: var(--sr-text-muted)">
          Desligado por padrão para sua privacidade (nunca grava Discord/navegador por engano). Se o isolamento falhar, o SeshReel avisa imediatamente.
        </span>
      </div>
      <ToggleSwitch
        checked={draft.obs.fallback_to_desktop_audio ?? false}
        label="Permitir fallback para áudio do desktop"
        onChange={(v) => (draft.obs.fallback_to_desktop_audio = v)}
      />
    </div>
  {/if}

  <div class="flex items-center justify-between pt-1">
    <span class="text-sm">{resolvedLang === 'en' ? 'Capture microphone' : 'Capturar microfone'}</span>
    <ToggleSwitch
      checked={draft.obs.record_microphone}
      label={resolvedLang === 'en' ? 'Capture microphone' : 'Capturar microfone'}
      onChange={(v) => {
        draft.obs.record_microphone = v;
        if (v && audioDevices.length === 0) {
          void refreshAudioDevices();
        }
      }}
    />
  </div>

  {#if draft.obs.record_microphone}
    <div class="flex items-end gap-2">
      <label class="grid flex-1 gap-1.5 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">{resolvedLang === 'en' ? 'Microphone' : 'Microfone'}</span>
        <select
          value={draft.obs.microphone_device ?? ''}
          onchange={(e) => {
            const val = (e.currentTarget as HTMLSelectElement).value;
            draft.obs.microphone_device = val === '' ? null : val;
          }}
          class="rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        >
          <option value="">
            {resolvedLang === 'en' ? 'Mirror from OBS' : 'Espelhar do OBS'}{obsCurrentMicLabel ? ` · ${obsCurrentMicLabel}` : ''}
          </option>
          <option value="default">{resolvedLang === 'en' ? 'System default' : 'Padrão do sistema'}</option>
          {#each audioDevices.filter((d) => !d.is_default) as dev}
            <option value={dev.id}>{dev.label}</option>
          {/each}
        </select>
      </label>
      <button
        type="button"
        onclick={refreshAudioDevices}
        disabled={loadingAudioDevices}
        aria-label={resolvedLang === 'en' ? 'Refresh microphones' : 'Atualizar microfones'}
        class="sr-spring flex h-10 w-10 shrink-0 cursor-pointer items-center justify-center rounded-xl"
        style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text-muted)"
      >
        <RotateCcw size={14} class={loadingAudioDevices ? 'animate-spin' : ''} />
      </button>
    </div>
  {/if}
</div>
