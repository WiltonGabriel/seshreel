<script lang="ts">
  import type { AppConfig } from '../../../lib/types';
  import ToggleSwitch from '../../common/ToggleSwitch.svelte';

  interface Props {
    draft: AppConfig;
    obsPassword: string;
    launchArgsText: string;
    secretsConfigured: string[];
  }

  let {
    draft = $bindable(),
    obsPassword = $bindable(),
    launchArgsText = $bindable(),
    secretsConfigured
  }: Props = $props();
</script>

<div class="grid gap-4 sm:grid-cols-3">
  <label class="grid gap-1.5 text-xs sm:col-span-2" style="color: var(--sr-text-muted)">
    <span class="sr-font-display font-semibold">Host</span>
    <input
      bind:value={draft.obs.host}
      class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
      style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
    />
  </label>
  <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
    <span class="sr-font-display font-semibold">Porta</span>
    <input
      type="number"
      min="1"
      max="65535"
      bind:value={draft.obs.port}
      class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
      style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
    />
  </label>
</div>

<div class="grid gap-4 sm:grid-cols-2">
  <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
    <div class="flex items-center justify-between">
      <span class="sr-font-display font-semibold">Senha</span>
      {#if secretsConfigured.includes('obs_password')}
        <span class="text-[11px]" style="color: var(--sr-success)">Salva no cofre</span>
      {/if}
    </div>
    <input
      type="password"
      bind:value={obsPassword}
      placeholder="••••••••"
      class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
      style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
    />
  </label>

  <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
    <span class="sr-font-display font-semibold">Executável</span>
    <input
      bind:value={draft.obs.executable_path}
      placeholder="obs"
      class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
      style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
    />
  </label>
</div>

<label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
  <span class="sr-font-display font-semibold">Argumentos</span>
  <input
    bind:value={launchArgsText}
    class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
    style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
  />
</label>

<div class="grid gap-3 sm:grid-cols-3">
  <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
    <span class="text-xs font-medium">Abrir minimizado</span>
    <ToggleSwitch
      checked={draft.obs.auto_launch}
      label="Abrir minimizado"
      onChange={(v) => (draft.obs.auto_launch = v)}
    />
  </div>
  <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
    <span class="text-xs font-medium">Fechar ao terminar</span>
    <ToggleSwitch
      checked={draft.obs.auto_close}
      label="Fechar ao terminar"
      onChange={(v) => (draft.obs.auto_close = v)}
    />
  </div>
  <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
    <span class="text-xs font-medium">Respeitar manual</span>
    <ToggleSwitch
      checked={draft.obs.respect_manual_recording}
      label="Respeitar manual"
      onChange={(v) => (draft.obs.respect_manual_recording = v)}
    />
  </div>
</div>
