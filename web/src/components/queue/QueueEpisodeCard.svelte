<script lang="ts">
  import { AlertTriangle, Clock, CloudUpload, Film, Merge, Pause, PauseCircle, Play, Sparkles, X } from 'lucide-svelte';
  import { formatTimer } from '../../lib/api';
  import type { TranslationDict } from '../../lib/i18n';
  import type { AppConfig, EditingPreset, Episode, EpisodeLiveProgress } from '../../lib/types';
  import EpisodeProgressInspector from './EpisodeProgressInspector.svelte';

  interface Props {
    episode: Episode;
    config: AppConfig;
    progress?: EpisodeLiveProgress;
    t: TranslationDict;
    pausingId: string | null;
    onTogglePause: (id: string) => Promise<void>;
    onRequestCancel: (ep: Episode, stageLabel: string) => void;
    onOpenSource: (id: string) => Promise<void>;
    onOpenEdited: (id: string) => Promise<void>;
    onStartNow: (id: string, preset?: EditingPreset | null, userContext?: string | null) => Promise<void>;
    onSnooze: (id: string, secs?: number) => Promise<void>;
    onSkipEdit: (id: string) => Promise<void>;
    onApprove: (id: string, title?: string, description?: string) => Promise<void>;
    onRetry: (id: string) => Promise<void>;
    onPublishWithoutAi: (id: string) => Promise<void>;
  }

  let {
    episode: ep,
    config,
    progress,
    t,
    pausingId,
    onTogglePause,
    onRequestCancel,
    onOpenSource,
    onOpenEdited,
    onStartNow,
    onSnooze,
    onSkipEdit,
    onApprove,
    onRetry,
    onPublishWithoutAi
  }: Props = $props();

  let preEditPreset = $state('');
  let preEditContext = $state<string | null>(null);
  let reviewTitle = $state<string | null>(null);
  let reviewDescription = $state<string | null>(null);
  let approving = $state(false);
  let busy = $state(false);

  const isPaused = $derived(ep.substate === 'paused_user' || Boolean(progress?.paused_by_user));
  const mergedCount = $derived(ep.processing_overrides?.merged_parts_count ?? 0);
  const afkCuts = $derived(ep.processing_overrides?.afk_cuts_count ?? 0);
  const afkRemovedSecs = $derived(ep.processing_overrides?.afk_removed_secs ?? 0);
  const showAfkBadge = $derived(
    (config.editing.show_afk_trim_summary ?? true) && afkCuts > 0 && afkRemovedSecs > 0
  );

  function formatAfkRemoved(secs: number): string {
    const m = Math.floor(secs / 60);
    const s = secs % 60;
    return m > 0 ? `${m}m${String(s).padStart(2, '0')}s` : `${s}s`;
  }
  const hasEditedPreview = $derived(
    ep.substate === 'awaiting_review' ||
      ep.substate === 'publishing' ||
      ep.state === 'uploading' ||
      Boolean(ep.final_file_path)
  );

  function formatFileSize(bytes: number): string {
    if (bytes <= 0) return '';
    const gb = bytes / (1024 * 1024 * 1024);
    if (gb >= 1) return `${gb.toFixed(1)} GB`;
    return `${Math.max(1, Math.round(bytes / (1024 * 1024)))} MB`;
  }

  const stageLabel = $derived.by(() => {
    if (ep.substate === 'merging') return 'Unindo partes';
    if (ep.substate === 'queued') return 'Na fila';
    if (ep.substate === 'awaiting_edit_confirm') return 'Aguardando confirmação';
    if (ep.substate === 'waiting_edit') {
      const rem = progress?.wait_remaining_secs;
      return rem != null ? `Edição em ${rem}s` : 'Aguardando edição';
    }
    if (ep.substate === 'publishing') return 'Publicando';
    if (ep.substate === 'awaiting_review') return 'Revisão';
    if (ep.substate === 'paused_quota') return 'Cota YouTube';
    if (ep.substate === 'paused_user') return t.queue.pausedByUser;
    if (ep.substate === 'editing') return 'Editando';
    if (ep.substate === 'subtitling') return 'Legendas';
    if (ep.substate === 'probing') return 'Analisando';
    if (ep.substate === 'extracting_frames') return 'Frames';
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
  });

  async function handleApprove() {
    approving = true;
    try {
      await onApprove(
        ep.id,
        reviewTitle ?? ep.title ?? undefined,
        reviewDescription ?? ep.description ?? undefined
      );
    } catch {
      // surfaced by App actionError banner
    } finally {
      approving = false;
    }
  }

  async function handleRetry() {
    if (busy) return;
    busy = true;
    try {
      await onRetry(ep.id);
    } finally {
      busy = false;
    }
  }

  async function handlePublishWithoutAi() {
    if (busy) return;
    busy = true;
    try {
      await onPublishWithoutAi(ep.id);
    } finally {
      busy = false;
    }
  }
</script>

<article class="sr-card rounded-2xl p-5 hover:-translate-y-0.5">
  <div class="flex items-start justify-between gap-3">
    <div>
      <div class="flex flex-wrap items-center gap-2">
        <span class="sr-font-display text-base font-semibold">
          {ep.title ?? ep.game_name ?? 'Episódio'}
        </span>
        <span
          class="sr-font-mono rounded-full px-2 py-0.5 text-[11px]"
          style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
        >
          #{String(ep.episode_number).padStart(2, '0')}
        </span>
        {#if mergedCount > 1}
          <span
            class="sr-font-display flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-semibold"
            style="background: var(--sr-accent-soft); color: var(--sr-accent)"
          >
            <Merge size={10} />
            {mergedCount} partes unidas
          </span>
        {/if}
        {#if showAfkBadge}
          <span
            class="sr-font-display rounded-full px-2 py-0.5 text-[10px] font-semibold"
            style="background: var(--sr-success-soft); color: var(--sr-success)"
          >
            {afkCuts} {afkCuts === 1 ? 'trecho AFK removido' : 'trechos AFK removidos'} (-{formatAfkRemoved(afkRemovedSecs)})
          </span>
        {/if}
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
        {#if ep.file_size_bytes > 0}
          <span>·</span>
          <span class="sr-font-mono">{formatFileSize(ep.file_size_bytes)}</span>
        {/if}
      </div>
    </div>

    <div class="flex shrink-0 flex-wrap items-center justify-end gap-2">
      <span
        class="sr-font-display flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-semibold"
        style={ep.state === 'failed'
          ? 'background: var(--sr-error-soft); color: var(--sr-error);'
          : ep.substate?.startsWith('paused')
            ? 'background: var(--sr-warning-soft); color: var(--sr-warning);'
            : ep.state === 'uploading' || ep.substate === 'merging'
              ? 'background: var(--sr-accent-soft); color: var(--sr-accent);'
              : 'background: var(--sr-info-soft); color: var(--sr-info);'}
      >
        {#if ep.state === 'failed'}
          <AlertTriangle size={12} />
        {:else if ep.substate?.startsWith('paused')}
          <PauseCircle size={12} />
        {:else if ep.substate === 'merging'}
          <Merge size={12} />
        {:else if ep.state === 'uploading'}
          <CloudUpload size={12} />
        {:else}
          <Sparkles size={12} />
        {/if}
        {stageLabel}
      </span>
      {#if (ep.state === 'processing' || ep.state === 'uploading') && ep.substate !== 'awaiting_review' && ep.substate !== 'merging'}
        <button
          type="button"
          disabled={pausingId === ep.id}
          title={isPaused ? t.queue.resumeAction : t.queue.pauseAction}
          aria-label={isPaused ? t.queue.resumeAction : t.queue.pauseAction}
          onclick={() => void onTogglePause(ep.id)}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-semibold disabled:opacity-60"
          style={isPaused
            ? 'background: var(--sr-accent-soft); color: var(--sr-accent);'
            : 'background: var(--sr-surface-high); color: var(--sr-text);'}
        >
          {#if isPaused}
            <Play size={12} />
            <span>{t.queue.resumeAction}</span>
          {:else}
            <Pause size={12} />
            <span>{t.queue.pauseAction}</span>
          {/if}
        </button>
      {/if}
      <button
        type="button"
        title={t.queue.cancelAction}
        aria-label={t.queue.cancelAction}
        onclick={() => onRequestCancel(ep, stageLabel)}
        class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-semibold"
        style="background: var(--sr-error-soft); color: var(--sr-error)"
      >
        <X size={12} />
        <span>{t.queue.cancelAction}</span>
      </button>
    </div>
  </div>

  {#if !ep.local_file_deleted && ep.substate !== 'merging'}
    <div class="mt-3 flex flex-wrap items-center gap-2">
      <button
        type="button"
        onclick={() => void onOpenSource(ep.id)}
        class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold"
        style="background: var(--sr-surface-high); color: var(--sr-text)"
      >
        <Film size={12} />
        <span>Ver vídeo bruto</span>
      </button>
      {#if hasEditedPreview}
        <button
          type="button"
          onclick={() => void onOpenEdited(ep.id)}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold"
          style="background: var(--sr-accent-soft); color: var(--sr-accent)"
        >
          <Play size={12} />
          <span>Ver vídeo editado</span>
        </button>
      {/if}
    </div>
  {/if}

  {#if ep.substate === 'waiting_edit' || ep.substate === 'awaiting_edit_confirm'}
    <div
      class="mt-4 flex flex-col gap-2.5 rounded-2xl p-3.5"
      style="background: var(--sr-surface-low); border: 1px solid rgba(245, 158, 11, 0.35)"
    >
      <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
        <span class="flex items-center gap-1.5 font-semibold" style="color: var(--sr-warning)">
          <Clock size={13} />
          {#if ep.substate === 'awaiting_edit_confirm'}
            Confira o vídeo bruto antes de iniciar a edição
          {:else if progress?.paused_by_game}
            Contagem pausada (jogo aberto)
          {:else if progress?.wait_remaining_secs != null}
            Iniciando edição em <strong class="sr-font-mono">{progress.wait_remaining_secs}s</strong>…
          {:else}
            Preparando início da edição…
          {/if}
        </span>
      </div>

      <div class="grid gap-2 sm:grid-cols-2">
        <select
          value={preEditPreset}
          onchange={(e) => {
            preEditPreset = (e.currentTarget as HTMLSelectElement).value;
          }}
          aria-label="Preset de edição para este vídeo"
          class="rounded-xl px-3 py-1.5 text-xs outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        >
          <option value="">Edição: Padrão ({config.editing.game_editing_preset ?? config.editing.preset})</option>
          <option value="none">Edição: Nenhuma (mais rápido)</option>
          <option value="basic">Edição: Básica (corta tela parada / AFK)</option>
          <option value="polished">Edição: Polida</option>
          <option value="ai_directed">Edição: Assistida por IA</option>
        </select>
        <input
          value={preEditContext ?? ep.user_context ?? ''}
          oninput={(e) => {
            preEditContext = (e.currentTarget as HTMLInputElement).value;
          }}
          placeholder="O que rolou nesse episódio? (opcional)"
          class="rounded-xl px-3 py-1.5 text-xs outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <button
          type="button"
          onclick={() => void onStartNow(
            ep.id,
            (preEditPreset || null) as EditingPreset | null,
            preEditContext ?? null
          )}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold text-white"
          style="background: var(--sr-accent)"
        >
          <Play size={12} />
          {ep.substate === 'awaiting_edit_confirm' ? 'Iniciar edição' : 'Iniciar agora'}
        </button>
        {#if ep.substate === 'waiting_edit'}
          <button
            type="button"
            onclick={() => void onSnooze(ep.id, 60)}
            class="sr-spring sr-font-display cursor-pointer rounded-full px-3 py-1.5 text-xs font-semibold"
            style="background: var(--sr-surface-high); color: var(--sr-text)"
          >
            +1 min
          </button>
        {/if}
      </div>
    </div>
  {:else if progress && (ep.state === 'processing' || ep.state === 'uploading')}
    <EpisodeProgressInspector
      episode={ep}
      {progress}
      {onTogglePause}
      {onSkipEdit}
    />
  {:else if ep.state === 'uploading' && ep.file_size_bytes > 0}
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
        value={reviewTitle ?? ep.title ?? ''}
        oninput={(e) => {
          reviewTitle = (e.currentTarget as HTMLInputElement).value;
        }}
        class="rounded-xl px-3 py-2 text-xs outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
      <textarea
        rows="3"
        value={reviewDescription ?? ep.description ?? ''}
        oninput={(e) => {
          reviewDescription = (e.currentTarget as HTMLTextAreaElement).value;
        }}
        class="rounded-xl px-3 py-2 text-xs outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      ></textarea>
      <div class="flex flex-wrap gap-2">
        <button
          type="button"
          disabled={approving}
          onclick={() => void handleApprove()}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-semibold text-white"
          style="background: var(--sr-accent)"
        >
          <CloudUpload size={12} />
          {approving
            ? 'Enviando…'
            : ep.destination === 'youtube'
              ? 'Enviar para o YouTube'
              : 'Salvar vídeo'}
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
        disabled={busy}
        onclick={() => void handleRetry()}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-semibold text-white"
        style="background: var(--sr-accent)"
      >
        {busy ? 'Reenviando…' : 'Retentar'}
      </button>
      <button
        type="button"
        disabled={busy}
        onclick={() => void handlePublishWithoutAi()}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-semibold"
        style="background: var(--sr-surface-high); color: var(--sr-text)"
      >
        Sem IA
      </button>
    </div>
  {/if}
</article>
