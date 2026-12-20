<script lang="ts">
  import { AlertTriangle, CheckCircle2, CloudUpload, PauseCircle, Sparkles, Square } from 'lucide-svelte';
  import { formatTimer } from '../lib/api';
  import type { TranslationDict } from '../lib/i18n';
  import type { AppConfig, Episode, Game, LiveRecordingStatus, SmartPauseStatus } from '../lib/types';
  import ReelLogo from '../components/common/ReelLogo.svelte';
  import VideoDropzone from '../components/queue/VideoDropzone.svelte';

  interface Props {
    recording: LiveRecordingStatus;
    obsConnected: boolean;
    games: Game[];
    config: AppConfig;
    items: Episode[];
    smartPause?: SmartPauseStatus | null;
    t: TranslationDict;
    onStop: () => void;
    onRetry: (id: string) => Promise<void>;
    onPublishWithoutAi: (id: string) => Promise<void>;
    onApprove: (id: string, title?: string, description?: string) => Promise<void>;
    onOpenGames: () => void;
    onImported: () => void;
  }

  let {
    recording,
    obsConnected,
    games,
    config,
    items,
    smartPause = null,
    t,
    onStop,
    onRetry,
    onPublishWithoutAi,
    onApprove,
    onOpenGames,
    onImported
  }: Props = $props();

  const enabledAppsCount = $derived(games.filter((g) => g.enabled).length);

  let reviewTitles = $state<Record<string, string>>({});
  let reviewDescriptions = $state<Record<string, string>>({});
  let approvingId = $state<string | null>(null);
  let busyId = $state<string | null>(null);

  async function handleApprove(ep: Episode) {
    approvingId = ep.id;
    try {
      await onApprove(
        ep.id,
        reviewTitles[ep.id] ?? ep.title ?? undefined,
        reviewDescriptions[ep.id] ?? ep.description ?? undefined
      );
    } catch {
      // error is surfaced by App actionError banner
    } finally {
      approvingId = null;
    }
  }

  async function handleRetry(id: string) {
    if (busyId === id) return;
    busyId = id;
    try {
      await onRetry(id);
    } finally {
      busyId = null;
    }
  }

  async function handlePublishWithoutAi(id: string) {
    if (busyId === id) return;
    busyId = id;
    try {
      await onPublishWithoutAi(id);
    } finally {
      busyId = null;
    }
  }

  const eqHeights = [0.45, 0.9, 0.65, 1, 0.5, 0.85, 0.4, 0.95, 0.6, 0.8];

  const splitProgress = $derived.by(() => {
    if (!recording.active || recording.next_split_in_secs == null) return 0;
    const total = Math.max(1, recording.elapsed_secs + recording.next_split_in_secs);
    return Math.min(1, recording.elapsed_secs / total);
  });

  const ringCirc = 2 * Math.PI * 24;
  const ringOffset = $derived(ringCirc * (1 - splitProgress));

  function stateLabel(ep: Episode): string {
    if (ep.substate === 'awaiting_review') return 'Revisão';
    if (ep.substate === 'paused_quota') return 'Cota YouTube';
    if (ep.substate === 'editing') return 'Editando';
    if (ep.substate === 'subtitling') return 'Legendas';
    if (ep.substate === 'ai_generating') return 'IA';
    if (ep.substate === 'rendering_thumbnail') return 'Capa';
    if (ep.substate?.startsWith('paused')) return t.queue.paused;
    switch (ep.state) {
      case 'recording':
        return t.queue.recording;
      case 'processing':
        return t.queue.processing;
      case 'uploading':
        return t.queue.uploading;
      case 'failed':
        return t.queue.failed;
      default:
        return t.queue.done;
    }
  }
</script>

<section class="anim-float-in flex flex-col gap-6">
  <!-- Pending Start-Delay Countdown -->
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
        onclick={onStop}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-4 py-2 text-xs font-semibold"
        style="background: var(--sr-surface-low); color: var(--sr-text); border: 1px solid var(--sr-border)"
      >
        Cancelar
      </button>
    </div>
  {/if}

  <!-- Live Capture Stage (shown only while actively recording) -->
  {#if recording.active}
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
            {#if recording.next_split_in_secs != null && recording.split_supported}
              <div class="text-xs" style="color: var(--sr-text-muted)">
                Corte em <span class="sr-font-mono">{formatTimer(recording.next_split_in_secs)}</span>
              </div>
            {/if}
          </div>

          {#if recording.split_supported && recording.next_split_in_secs != null}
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

          <button
            type="button"
            onclick={onStop}
            class="sr-spring sr-font-display flex cursor-pointer items-center gap-2 rounded-full px-5 py-2.5 text-sm font-semibold text-white hover:-translate-y-0.5"
            style="background: var(--sr-coral); box-shadow: 0 10px 24px -8px rgba(255, 107, 74, 0.55);"
          >
            <Square size={14} fill="currentColor" />
            <span>Parar</span>
          </button>
        </div>
      </div>
    </div>
  {:else}
    {#if config.mode !== 'creator'}
      <div class="flex flex-wrap items-center justify-between gap-3 px-1">
        <div class="flex flex-wrap items-center gap-2.5 text-xs" style="color: var(--sr-text-muted)">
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
        </div>

        {#if enabledAppsCount === 0}
          <button
            type="button"
            onclick={onOpenGames}
            class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1 text-[11px] font-semibold"
            style="background: var(--sr-surface-high); color: var(--sr-text)"
          >
            Adicionar app ou jogo
          </button>
        {/if}
      </div>
    {/if}

    <VideoDropzone {games} {config} {onImported} />
  {/if}

  <!-- Pipeline cards -->
  <div class="flex flex-col gap-3">
    <div class="flex items-center justify-between px-1">
      <div class="flex items-center gap-2.5">
        <h2 class="sr-font-display text-sm font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
          {t.queue.title}
        </h2>
        {#if smartPause?.paused && !recording.active}
          <span
            class="sr-font-display flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[11px] font-semibold"
            style="background: var(--sr-warning-soft); color: var(--sr-warning)"
          >
            <PauseCircle size={12} />
            {smartPause.reason ?? t.queue.paused}
          </span>
        {/if}
      </div>
      <span class="sr-font-mono text-xs" style="color: var(--sr-text-muted)">
        {items.length}
      </span>
    </div>

    {#if items.length === 0}
      <div class="sr-card flex items-center justify-between rounded-2xl px-6 py-8">
        <div class="flex items-center gap-3.5" style="color: var(--sr-text-muted)">
          <CheckCircle2 size={20} style="color: var(--sr-success)" />
          <span class="text-sm">{t.queue.empty}</span>
        </div>
      </div>
    {:else}
      <div class="grid gap-3 md:grid-cols-2">
        {#each items as ep (ep.id)}
          <article class="sr-card rounded-2xl p-5 hover:-translate-y-0.5">
            <div class="flex items-start justify-between gap-3">
              <div>
                <div class="flex items-center gap-2">
                  <span class="sr-font-display text-base font-semibold">
                    {ep.title ?? ep.game_name ?? 'Episódio'}
                  </span>
                  <span
                    class="sr-font-mono rounded-full px-2 py-0.5 text-[11px]"
                    style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
                  >
                    #{String(ep.episode_number).padStart(2, '0')}
                  </span>
                </div>
                <div class="mt-1 flex flex-wrap items-center gap-2 text-xs" style="color: var(--sr-text-muted)">
                  <span>{ep.destination === 'youtube' ? 'YouTube' : 'Local'}</span>
                  {#if ep.is_short}
                    <span class="rounded-full px-2 py-0.5 text-[10px] font-semibold" style="background: var(--sr-accent-soft); color: var(--sr-accent)">Short</span>
                  {/if}
                  {#if ep.duration_secs > 0}
                    <span>·</span>
                    <span class="sr-font-mono">{formatTimer(ep.duration_secs)}</span>
                  {/if}
                </div>
              </div>

              <span
                class="sr-font-display flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-semibold"
                style={ep.state === 'failed'
                  ? 'background: var(--sr-error-soft); color: var(--sr-error);'
                  : ep.substate?.startsWith('paused')
                    ? 'background: var(--sr-warning-soft); color: var(--sr-warning);'
                    : ep.state === 'uploading'
                      ? 'background: var(--sr-accent-soft); color: var(--sr-accent);'
                      : 'background: var(--sr-info-soft); color: var(--sr-info);'}
              >
                {#if ep.state === 'failed'}
                  <AlertTriangle size={12} />
                {:else if ep.substate?.startsWith('paused')}
                  <PauseCircle size={12} />
                {:else if ep.state === 'uploading'}
                  <CloudUpload size={12} />
                {:else}
                  <Sparkles size={12} />
                {/if}
                {stateLabel(ep)}
              </span>
            </div>

            {#if ep.state === 'uploading' && ep.file_size_bytes > 0}
              <div class="mt-4 flex flex-col gap-1.5">
                <div class="h-2 overflow-hidden rounded-full" style="background: var(--sr-surface-high)">
                  <div
                    class="sr-shimmer-ribbon h-full rounded-full"
                    style="width: {Math.min(100, Math.round((ep.youtube_bytes_uploaded / ep.file_size_bytes) * 100))}%"
                  ></div>
                </div>
                <span class="sr-font-mono text-xs" style="color: var(--sr-text-muted)">
                  {Math.min(100, Math.round((ep.youtube_bytes_uploaded / ep.file_size_bytes) * 100))}%
                </span>
              </div>
            {/if}

            {#if ep.substate === 'awaiting_review'}
              <div class="mt-3 flex flex-col gap-2">
                <input
                  value={reviewTitles[ep.id] ?? ep.title ?? ''}
                  oninput={(e) => {
                    reviewTitles[ep.id] = (e.currentTarget as HTMLInputElement).value;
                  }}
                  class="rounded-xl px-3 py-2 text-xs outline-none"
                  style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
                />
                <textarea
                  rows="3"
                  value={reviewDescriptions[ep.id] ?? ep.description ?? ''}
                  oninput={(e) => {
                    reviewDescriptions[ep.id] = (e.currentTarget as HTMLTextAreaElement).value;
                  }}
                  class="rounded-xl px-3 py-2 text-xs outline-none"
                  style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
                ></textarea>
                <div class="flex flex-wrap gap-2">
                  <button
                    type="button"
                    disabled={approvingId === ep.id}
                    onclick={() => void handleApprove(ep)}
                    class="sr-spring sr-font-display cursor-pointer rounded-full px-4 py-1.5 text-xs font-semibold text-white"
                    style="background: var(--sr-accent)"
                  >
                    {approvingId === ep.id ? 'Publicando…' : 'Publicar'}
                  </button>
                </div>
              </div>
            {/if}

            {#if ep.state === 'failed'}
              {#if ep.error_message}
                <p class="mt-3 rounded-xl px-3 py-2 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
                  {ep.error_message}
                </p>
              {/if}
              <div class="mt-3 flex flex-wrap gap-2">
                <button
                  type="button"
                  disabled={busyId === ep.id}
                  onclick={() => void handleRetry(ep.id)}
                  class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-semibold text-white"
                  style="background: var(--sr-accent)"
                >
                  {busyId === ep.id ? 'Reenviando…' : 'Retentar'}
                </button>
                <button
                  type="button"
                  disabled={busyId === ep.id}
                  onclick={() => void handlePublishWithoutAi(ep.id)}
                  class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-semibold"
                  style="background: var(--sr-surface-high); color: var(--sr-text)"
                >
                  Sem IA
                </button>
              </div>
            {/if}
          </article>
        {/each}
      </div>
    {/if}
  </div>
</section>
