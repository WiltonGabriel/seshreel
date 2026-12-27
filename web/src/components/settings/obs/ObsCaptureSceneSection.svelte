<script lang="ts">
  import type { ResolvedLang } from '../../../lib/i18n';
  import type { AppConfig, SystemDiagnosticsInfo } from '../../../lib/types';
  import ToggleSwitch from '../../common/ToggleSwitch.svelte';

  interface Props {
    draft: AppConfig;
    resolvedLang: ResolvedLang;
    sysInfo?: SystemDiagnosticsInfo | null;
  }

  let { draft = $bindable(), resolvedLang, sysInfo = null }: Props = $props();
</script>

<div class="grid gap-4 sm:grid-cols-2">
  <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
    <span class="sr-font-display font-semibold">Cena dedicada</span>
    <input
      bind:value={draft.obs.capture_scene}
      placeholder="SeshReel"
      class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
      style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
    />
  </label>
  <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
    <span class="sr-font-display font-semibold">Modo de captura</span>
    <select
      bind:value={draft.obs.capture_mode}
      class="rounded-xl px-3.5 py-2.5 text-sm outline-none"
      style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
    >
      <option value="auto">Automático (jogo/janela)</option>
      <option value="game_capture">Game Capture (Windows)</option>
      <option value="vkcapture">VKCapture (Linux)</option>
      <option value="window">Janela (PipeWire/X11)</option>
    </select>
  </label>
</div>

<div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
  <span class="text-sm">{resolvedLang === 'en' ? 'Switch scene automatically when recording' : 'Trocar cena automaticamente ao gravar'}</span>
  <ToggleSwitch
    checked={draft.obs.auto_switch_scene}
    label={resolvedLang === 'en' ? 'Switch scene automatically' : 'Trocar cena automaticamente'}
    onChange={(v) => (draft.obs.auto_switch_scene = v)}
  />
</div>

<div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
  <span class="text-sm">{resolvedLang === 'en' ? 'Auto-fit game scale to canvas' : 'Autoajustar escala ao canvas'}</span>
  <ToggleSwitch
    checked={draft.obs.auto_fit_canvas}
    label={resolvedLang === 'en' ? 'Auto-fit game scale to canvas' : 'Autoajustar escala ao canvas'}
    onChange={(v) => (draft.obs.auto_fit_canvas = v)}
  />
</div>

<div class="flex items-center justify-between gap-3 rounded-2xl p-4" style="background: var(--sr-surface-low)">
  <div class="min-w-0">
    <span class="block text-sm">Coleção de cenas exclusiva SeshReel</span>
    <span class="block text-[11px]" style="color: var(--sr-text-muted)">
      Isola suas cenas pessoais e evita o popup de compartilhamento de tela (PipeWire) no Linux Wayland.
    </span>
  </div>
  <ToggleSwitch
    checked={draft.obs.use_isolated_collection ?? true}
    label="Usar coleção exclusiva SeshReel"
    onChange={(v) => (draft.obs.use_isolated_collection = v)}
  />
</div>

{#if sysInfo?.obs_pipewire_hint}
  <div
    class="rounded-2xl px-4 py-3 text-xs leading-relaxed"
    style="background: var(--sr-warning-soft); border: 1px solid rgba(245, 158, 11, 0.35); color: var(--sr-text)"
  >
    <strong style="color: var(--sr-warning)">Aviso de compartilhamento de tela (PipeWire):</strong>
    {sysInfo.obs_pipewire_hint}
  </div>
{/if}
