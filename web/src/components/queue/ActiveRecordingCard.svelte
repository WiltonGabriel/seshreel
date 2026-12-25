<script lang="ts">
  import { Square, X } from 'lucide-svelte';
  import { formatTimer } from '../../lib/api';
  import type { TranslationDict } from '../../lib/i18n';
  import type { LiveRecordingStatus } from '../../lib/types';
  import ConfirmButton from '../common/ConfirmButton.svelte';
  import ReelLogo from '../common/ReelLogo.svelte';

  interface Props {
    recording: LiveRecordingStatus;
    t: TranslationDict;
    onStop: () => void;
    onRequestCancelPending: () => void;
    onRequestCancelRecording: () => void;
  }

  let {
    recording,
    t,
    onStop,
    onRequestCancelPending,
    onRequestCancelRecording
  }: Props = $props();

  const eqHeights = [0.45, 0.9, 0.65, 1, 0.5, 0.85, 0.4, 0.95, 0.6, 0.8];

  const splitProgress = $derived.by(() => {
    if (!recording.active || recording.next_split_in_secs == null) return 0;
    const total = Math.max(1, recording.elapsed_secs + recording.next_split_in_secs);
    return Math.min(1, recording.elapsed_secs / total);
  });

  const ringCirc = 2 * Math.PI * 24;
  const ringOffset = $derived(ringCirc * (1 - splitProgress));
</script>

{#if !recording.active && recording.pending_start_in_secs != null && recording.pending_game_name}
  <div
    class="flex flex-wrap items-center justify-between gap-4 rounded-3xl px-6 py-4"
    style="background: var(--sr-warning-soft); border: 1px solid rgba(245, 158, 11, 0.35); color: var(--sr-text)"
  >
    <div class="flex flex-col gap-0.5">
      <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-warning)">
        Aguardando início da gravação
      </span>
      <span class="text-sm">
        Iniciando gravação de <strong>{recording.pending_game_name}</strong> em
        <strong class="sr-font-mono">{recording.pending_start_in_secs}s</strong>…
      </span>
    </div>
    <button
      type="button"
      onclick={onRequestCancelPending}
      class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-2 text-xs font-semibold"
      style="background: var(--sr-surface-low); color: var(--sr-error); border: 1px solid rgba(239, 68, 68, 0.35)"
    >
      <X size={13} />
      <span>{t.queue.cancelAction}</span>
    </button>
  </div>
{:else if recording.active}
  <div
    class="relative overflow-hidden rounded-3xl p-7"
    style="background: linear-gradient(135deg, rgba(255, 107, 74, 0.16), var(--sr-surface-low) 55%, rgba(109, 93, 252, 0.14)); border: 1px solid rgba(255, 107, 74, 0.35); box-shadow: 0 24px 60px -24px rgba(255, 107, 74, 0.32);"
  >
    <div class="relative z-10 flex flex-col gap-6 md:flex-row md:items-center md:justify-between">
      <div class="flex items-center gap-5">
        <div
          class="flex h-16 w-16 shrink-0 items-center justify-center rounded-2xl"
          style="background: rgba(255, 107, 74, 0.18); color: var(--sr-coral); border: 1px solid rgba(255, 107, 74, 0.4);"
        >
          <ReelLogo size={38} spinning={true} fast={true} />
        </div>

        <div class="flex flex-col gap-1.5">
          <div class="flex items-center gap-2.5">
            <span
              class="anim-rec-pulse inline-flex h-2.5 w-2.5 rounded-full"
              style="background: var(--sr-coral)"
            ></span>
            <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-coral)">
              Gravando
            </span>
            {#if recording.episode_number != null}
              <span
                class="sr-font-mono rounded-full px-2.5 py-0.5 text-[11px] font-semibold"
                style="background: var(--sr-surface-high); color: var(--sr-text)"
              >
                #{String(recording.episode_number).padStart(2, '0')}
              </span>
            {/if}
          </div>
          <h1 class="sr-font-display text-3xl font-bold tracking-tight">
            {recording.game_name ?? 'Sessão ativa'}
          </h1>
          <div class="mt-1 flex h-5 items-end gap-1" aria-hidden="true">
            {#each eqHeights as h, i}
              <span
                class="sr-eq-bar w-1 rounded-full"
                style="height: {Math.round(h * 18)}px; background: var(--sr-coral); opacity: 0.8; animation-delay: {i * 0.11}s;"
              ></span>
            {/each}
          </div>
        </div>
      </div>

      <div class="flex flex-wrap items-center gap-5">
        <div class="text-right">
          <div class="sr-font-mono text-4xl font-semibold tracking-tight">
            {formatTimer(recording.elapsed_secs)}
          </div>
          {#if recording.next_split_in_secs != null}
            <div class="text-xs" style="color: var(--sr-text-muted)">
              Corte em <span class="sr-font-mono">{formatTimer(recording.next_split_in_secs)}</span>
            </div>
          {/if}
        </div>

        {#if recording.next_split_in_secs != null}
          <svg width="56" height="56" viewBox="0 0 56 56" aria-hidden="true" class="shrink-0">
            <circle cx="28" cy="28" r="24" fill="none" stroke="var(--sr-border-strong)" stroke-width="4" />
            <circle
              cx="28"
              cy="28"
              r="24"
              fill="none"
              stroke="var(--sr-coral)"
              stroke-width="4"
              stroke-linecap="round"
              stroke-dasharray={ringCirc}
              stroke-dashoffset={ringOffset}
              transform="rotate(-90 28 28)"
            />
          </svg>
        {/if}

        {#if recording.elapsed_secs >= 60}
          <ConfirmButton
            label="Parar"
            confirmLabel="Parar gravação?"
            danger={true}
            onConfirm={onStop}
            class="sr-spring sr-font-display flex cursor-pointer items-center gap-2 rounded-full px-5 py-2.5 text-sm font-semibold text-white hover:-translate-y-0.5"
            style="background: var(--sr-coral); box-shadow: 0 10px 24px -8px rgba(255, 107, 74, 0.55);"
          >
            {#snippet icon()}
              <Square size={14} fill="currentColor" />
            {/snippet}
          </ConfirmButton>
        {:else}
          <button
            type="button"
            onclick={onStop}
            class="sr-spring sr-font-display flex cursor-pointer items-center gap-2 rounded-full px-5 py-2.5 text-sm font-semibold text-white hover:-translate-y-0.5"
            style="background: var(--sr-coral); box-shadow: 0 10px 24px -8px rgba(255, 107, 74, 0.55);"
          >
            <Square size={14} fill="currentColor" />
            <span>Parar</span>
          </button>
        {/if}

        <button
          type="button"
          onclick={onRequestCancelRecording}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-2.5 text-xs font-semibold"
          style="background: var(--sr-error-soft); color: var(--sr-error); border: 1px solid rgba(239, 68, 68, 0.35)"
        >
          <X size={14} />
          <span>{t.queue.cancelAction}</span>
        </button>
      </div>
    </div>
  </div>
{/if}
