<script lang="ts">
  import { Power, PowerOff } from 'lucide-svelte';
  import type { TranslationDict } from '../../lib/i18n';
  import ToggleSwitch from '../common/ToggleSwitch.svelte';

  interface Props {
    recordingEnabled: boolean;
    enabledAppsCount: number;
    obsConnected: boolean;
    t: TranslationDict;
    onToggle: (next: boolean) => void | Promise<void>;
    onOpenGames: () => void;
  }

  let {
    recordingEnabled,
    enabledAppsCount,
    obsConnected,
    t,
    onToggle,
    onOpenGames
  }: Props = $props();
</script>

<div
  class="flex flex-wrap items-center justify-between gap-4 rounded-3xl px-5 py-3.5 transition-colors"
  style={recordingEnabled
    ? 'background: var(--sr-surface-low); border: 1px solid var(--sr-border);'
    : 'background: var(--sr-error-soft); border: 1px solid rgba(239, 68, 68, 0.35);'}
>
  <div class="flex flex-wrap items-center gap-3 text-xs" style="color: var(--sr-text-muted)">
    <div
      class="flex h-9 w-9 shrink-0 items-center justify-center rounded-2xl"
      style={recordingEnabled
        ? 'background: var(--sr-success-soft); color: var(--sr-success);'
        : 'background: rgba(239, 68, 68, 0.16); color: var(--sr-error);'}
    >
      {#if recordingEnabled}
        <Power size={17} />
      {:else}
        <PowerOff size={17} />
      {/if}
    </div>
    <div class="flex flex-col gap-0.5">
      <div class="flex flex-wrap items-center gap-2">
        <span class="sr-font-display text-sm font-semibold" style="color: var(--sr-text)">
          {recordingEnabled ? t.queue.recordingOn : t.queue.recordingOff}
        </span>
        {#if recordingEnabled}
          <span
            class="anim-live-dot inline-flex h-2 w-2 rounded-full"
            style="background: var(--sr-success)"
          ></span>
          <span>
            Monitoramento automático ativo · <strong style="color: var(--sr-text)">{enabledAppsCount}</strong>
            {enabledAppsCount === 1 ? ' app' : ' apps'}
          </span>
          <span
            class="sr-font-display rounded-full px-2.5 py-0.5 text-[11px] font-semibold"
            style={obsConnected
              ? 'background: var(--sr-success-soft); color: var(--sr-success);'
              : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
          >
            {obsConnected ? t.queue.obsActive : 'OBS em espera'}
          </span>
        {:else}
          <span class="text-xs" style="color: var(--sr-error)">
            {t.queue.recordingOffHint}
          </span>
        {/if}
      </div>
    </div>
  </div>

  <div class="flex items-center gap-3">
    {#if recordingEnabled && enabledAppsCount === 0}
      <button
        type="button"
        onclick={onOpenGames}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-[11px] font-semibold"
        style="background: var(--sr-surface-high); color: var(--sr-text)"
      >
        Adicionar app ou jogo
      </button>
    {/if}
    <ToggleSwitch
      checked={recordingEnabled}
      label={t.queue.toggleRecordingLabel}
      onChange={onToggle}
    />
  </div>
</div>
