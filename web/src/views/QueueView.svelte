<script lang="ts">
  import { AlertTriangle, Check, CheckCircle2, ChevronDown, ChevronUp, Clock, CloudUpload, Copy, ExternalLink, Film, FolderOpen, FolderSearch, Pause, PauseCircle, Play, Sparkles, X } from 'lucide-svelte';
  import { onMount } from 'svelte';
  import { api, formatTimer } from '../lib/api';
  import type { TranslationDict } from '../lib/i18n';
  import type {
    AppConfig,
    EditingPreset,
    Episode,
    EpisodeLiveProgress,
    Game,
    LiveRecordingStatus,
    RecoverableRecording,
    SmartPauseStatus
  } from '../lib/types';
  import ActiveRecordingCard from '../components/queue/ActiveRecordingCard.svelte';
  import CancelConfirmModal from '../components/queue/CancelConfirmModal.svelte';
  import EpisodeProgressInspector from '../components/queue/EpisodeProgressInspector.svelte';
  import RecordingToggleBar from '../components/queue/RecordingToggleBar.svelte';
  import VideoDropzone from '../components/queue/VideoDropzone.svelte';

  interface Props {
    recording: LiveRecordingStatus;
    obsConnected: boolean;
    games: Game[];
    config: AppConfig;
    items: Episode[];
    completedToday?: Episode[];
    progressMap?: Record<string, EpisodeLiveProgress>;
    smartPause?: SmartPauseStatus | null;
    t: TranslationDict;
    onStop: () => void;
    onCancelRecording: (deleteFile: boolean) => Promise<void>;
    onToggleRecordingEnabled: (enabled: boolean) => Promise<void>;
    onRetry: (id: string) => Promise<void>;
    onPublishWithoutAi: (id: string) => Promise<void>;
    onApprove: (id: string, title?: string, description?: string) => Promise<void>;
    onStartNow: (id: string, preset?: EditingPreset | null, userContext?: string | null) => Promise<void>;
    onSnooze: (id: string, secs?: number) => Promise<void>;
    onSkipEdit: (id: string) => Promise<void>;
    onTogglePause: (id: string) => Promise<void>;
    onDiscard: (id: string, deleteFile: boolean) => Promise<void>;
    onOpenSource: (id: string) => Promise<void>;
    onOpenEdited: (id: string) => Promise<void>;
    onOpenGames: () => void;
    onImported: () => void;
  }

  let {
    recording,
    obsConnected,
    games,
    config,
    items,
    completedToday = [],
    progressMap = {},
    smartPause = null,
    t,
    onStop,
    onCancelRecording,
    onToggleRecordingEnabled,
    onRetry,
    onPublishWithoutAi,
    onApprove,
    onStartNow,
    onSnooze,
    onSkipEdit,
    onTogglePause,
    onDiscard,
    onOpenSource,
    onOpenEdited,
    onOpenGames,
    onImported
  }: Props = $props();

  let preEditPresets = $state<Record<string, string>>({});
  let preEditContexts = $state<Record<string, string>>({});
  let completedOpen = $state(true);
  let copiedCompletedId = $state<string | null>(null);
  let pausingId = $state<string | null>(null);

  function isEpisodePaused(ep: Episode): boolean {
    return ep.substate === 'paused_user' || Boolean(progressMap[ep.id]?.paused_by_user);
  }

  async function handleTogglePause(id: string) {
    if (pausingId === id) return;
    pausingId = id;
    try {
      await onTogglePause(id);
    } finally {
      pausingId = null;
    }
  }

  function formatCompletedTime(iso: string | null): string {
    if (!iso) return '';
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return '';
    return d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
  }

  async function copyCompletedLink(ep: Episode) {
    if (!ep.youtube_video_id) return;
    await navigator.clipboard?.writeText(`https://youtu.be/${ep.youtube_video_id}`);
    copiedCompletedId = ep.id;
    setTimeout(() => {
      if (copiedCompletedId === ep.id) copiedCompletedId = null;
    }, 1800);
  }

  const enabledAppsCount = $derived(games.filter((g) => g.enabled).length);
  const recordingEnabled = $derived(
    recording.recording_enabled ?? config.rules.recording_enabled ?? true
  );

  interface CancelTarget {
    kind: 'pending' | 'recording' | 'episode';
    episodeId?: string;
    itemTitle: string;
    stageLabel: string;
    canDeleteFile: boolean;
  }

  let cancelTarget = $state<CancelTarget | null>(null);
  let cancelling = $state(false);
  let togglingEnabled = $state(false);

  async function handleToggleRecordingEnabled(next: boolean) {
    if (togglingEnabled) return;
    togglingEnabled = true;
    try {
      await onToggleRecordingEnabled(next);
    } finally {
      togglingEnabled = false;
    }
  }

  async function confirmCancel(deleteFile: boolean) {
    const target = cancelTarget;
    if (!target || cancelling) return;
    cancelling = true;
    try {
      if (target.kind === 'episode' && target.episodeId) {
        await onDiscard(target.episodeId, deleteFile);
      } else {
        await onCancelRecording(deleteFile);
      }
      cancelTarget = null;
    } finally {
      cancelling = false;
    }
  }

  let reviewTitles = $state<Record<string, string>>({});
  let reviewDescriptions = $state<Record<string, string>>({});
  let approvingId = $state<string | null>(null);
  let busyId = $state<string | null>(null);
  let orphans = $state<RecoverableRecording[]>([]);
  let scanningOrphans = $state(false);
  let orphanGames = $state<Record<string, number>>({});
  let importingOrphan = $state<string | null>(null);
  let ignoredPaths = $state<string[]>([]);

  const IGNORED_STORAGE_KEY = 'seshreel_ignored_orphans_v1';

  const visibleOrphans = $derived(
    orphans.filter((o) => !ignoredPaths.includes(o.file_path))
  );

  function loadIgnored() {
    try {
      const raw = localStorage.getItem(IGNORED_STORAGE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw);
        if (Array.isArray(parsed)) ignoredPaths = parsed;
      }
    } catch {
      // ignore storage errors
    }
  }

  function ignoreOrphan(path: string) {
    if (!ignoredPaths.includes(path)) {
      ignoredPaths = [...ignoredPaths, path];
      try {
        localStorage.setItem(IGNORED_STORAGE_KEY, JSON.stringify(ignoredPaths));
      } catch {
        // ignore storage errors
      }
    }
  }

  async function scanOrphans() {
    scanningOrphans = true;
    try {
      const found = await api.scanRecoverableRecordings();
      orphans = found;
      const nextGames = { ...orphanGames };
      for (const item of found) {
        if (nextGames[item.file_path] == null) {
          const fallback = item.suggested_game_id ?? games[0]?.id;
          if (fallback != null) nextGames[item.file_path] = fallback;
        }
      }
      orphanGames = nextGames;
    } catch {
      // non-fatal background scan
    } finally {
      scanningOrphans = false;
    }
  }

  async function queueOrphan(item: RecoverableRecording) {
    importingOrphan = item.file_path;
    try {
      const gameId = orphanGames[item.file_path] ?? item.suggested_game_id ?? games[0]?.id ?? null;
      await api.importVideo({
        filePath: item.file_path,
        gameId,
        copyIntoImports: false
      });
      orphans = orphans.filter((o) => o.file_path !== item.file_path);
      onImported();
    } finally {
      importingOrphan = null;
    }
  }

  function formatFileSize(bytes: number): string {
    if (bytes <= 0) return '';
    const gb = bytes / (1024 * 1024 * 1024);
    if (gb >= 1) return `${gb.toFixed(1)} GB`;
    return `${Math.max(1, Math.round(bytes / (1024 * 1024)))} MB`;
  }

  onMount(() => {
    loadIgnored();
    void scanOrphans();
  });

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

  function hasEditedPreview(ep: Episode): boolean {
    return (
      ep.substate === 'awaiting_review' ||
      ep.substate === 'publishing' ||
      ep.state === 'uploading' ||
      Boolean(ep.final_file_path)
    );
  }

  function stateLabel(ep: Episode): string {
    if (ep.substate === 'queued') return 'Na fila';
    if (ep.substate === 'awaiting_edit_confirm') return 'Aguardando confirmação';
    if (ep.substate === 'waiting_edit') {
      const rem = progressMap[ep.id]?.wait_remaining_secs;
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
  }
</script>

<section class="anim-float-in flex flex-col gap-6">
  {#if config.mode !== 'creator'}
    <RecordingToggleBar
      {recordingEnabled}
      {enabledAppsCount}
      {obsConnected}
      {t}
      onToggle={(next) => void handleToggleRecordingEnabled(next)}
      {onOpenGames}
    />
  {/if}

  <ActiveRecordingCard
    {recording}
    {t}
    {onStop}
    onRequestCancelPending={() => {
      cancelTarget = {
        kind: 'pending',
        itemTitle: recording.pending_game_name ?? 'Sessão agendada',
        stageLabel: 'Aguardando início',
        canDeleteFile: false
      };
    }}
    onRequestCancelRecording={() => {
      cancelTarget = {
        kind: 'recording',
        itemTitle: recording.game_name ?? 'Sessão ativa',
        stageLabel: t.queue.recording,
        canDeleteFile: true
      };
    }}
  />

  {#if !recording.active}
    <VideoDropzone {games} {config} {onImported} />
  {/if}

  <!-- Recoverable untracked videos banner -->
  {#if visibleOrphans.length > 0}
    <div
      class="flex flex-col gap-3 rounded-3xl p-5"
      style="background: var(--sr-warning-soft); border: 1px solid rgba(245, 158, 11, 0.35); color: var(--sr-text)"
    >
      <div class="flex flex-wrap items-center justify-between gap-2">
        <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-warning)">
          Vídeos não enviados encontrados no disco ({visibleOrphans.length})
        </span>
        <span class="text-[11px]" style="color: var(--sr-text-muted)">
          Arquivos gravados pelo OBS que ainda não entraram na fila.
        </span>
      </div>
      <div class="flex flex-col gap-2">
        {#each visibleOrphans as item (item.file_path)}
          <div
            class="flex flex-wrap items-center justify-between gap-2 rounded-2xl px-4 py-3"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)"
          >
            <div class="min-w-0 flex-1">
              <span class="sr-font-mono block truncate text-xs font-semibold">{item.file_name}</span>
              <span class="text-[10px]" style="color: var(--sr-text-muted)">
                {formatFileSize(item.size_bytes)} · {item.file_path}
              </span>
            </div>
            <div class="flex flex-wrap items-center gap-2">
              {#if games.length > 0}
                <select
                  value={orphanGames[item.file_path] ?? item.suggested_game_id ?? games[0]?.id}
                  onchange={(e) => {
                    orphanGames[item.file_path] = Number((e.currentTarget as HTMLSelectElement).value);
                  }}
                  aria-label="App ou jogo do vídeo"
                  class="rounded-full px-3 py-1.5 text-[11px] outline-none"
                  style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
                >
                  {#each games as g}
                    <option value={g.id}>{g.name}</option>
                  {/each}
                </select>
              {/if}
              <button
                type="button"
                disabled={importingOrphan === item.file_path}
                onclick={() => void queueOrphan(item)}
                class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-[11px] font-semibold text-white"
                style="background: var(--sr-accent)"
              >
                {importingOrphan === item.file_path ? 'Enviando…' : 'Enviar pra Fila'}
              </button>
              <button
                type="button"
                onclick={() => ignoreOrphan(item.file_path)}
                class="sr-spring sr-font-display cursor-pointer rounded-full px-3 py-1.5 text-[11px] font-semibold"
                style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
              >
                Ignorar
              </button>
            </div>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  <!-- Pipeline cards -->
  <div class="flex flex-col gap-3">
    <div class="flex flex-wrap items-center justify-between gap-2 px-1">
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
      <div class="flex items-center gap-2.5">
        <button
          type="button"
          onclick={() => void scanOrphans()}
          disabled={scanningOrphans}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          <FolderSearch size={12} />
          {scanningOrphans ? 'Procurando…' : 'Procurar vídeos não enviados'}
        </button>
        <span class="sr-font-mono text-xs" style="color: var(--sr-text-muted)">
          {items.length}
        </span>
      </div>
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
                {#if (ep.state === 'processing' || ep.state === 'uploading') && ep.substate !== 'awaiting_review'}
                  <button
                    type="button"
                    disabled={pausingId === ep.id}
                    title={isEpisodePaused(ep) ? t.queue.resumeAction : t.queue.pauseAction}
                    aria-label={isEpisodePaused(ep) ? t.queue.resumeAction : t.queue.pauseAction}
                    onclick={() => void handleTogglePause(ep.id)}
                    class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-semibold disabled:opacity-60"
                    style={isEpisodePaused(ep)
                      ? 'background: var(--sr-accent-soft); color: var(--sr-accent);'
                      : 'background: var(--sr-surface-high); color: var(--sr-text);'}
                  >
                    {#if isEpisodePaused(ep)}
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
                  onclick={() => {
                    cancelTarget = {
                      kind: 'episode',
                      episodeId: ep.id,
                      itemTitle: ep.title ?? ep.game_name ?? `Episódio #${String(ep.episode_number).padStart(2, '0')}`,
                      stageLabel: stateLabel(ep),
                      canDeleteFile: true
                    };
                  }}
                  class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-semibold"
                  style="background: var(--sr-error-soft); color: var(--sr-error)"
                >
                  <X size={12} />
                  <span>{t.queue.cancelAction}</span>
                </button>
              </div>
            </div>

            {#if !ep.local_file_deleted}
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
                {#if hasEditedPreview(ep)}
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
                    {:else if progressMap[ep.id]?.paused_by_game}
                      Contagem pausada (jogo aberto)
                    {:else if progressMap[ep.id]?.wait_remaining_secs != null}
                      Iniciando edição em <strong class="sr-font-mono">{progressMap[ep.id]?.wait_remaining_secs}s</strong>…
                    {:else}
                      Preparando início da edição…
                    {/if}
                  </span>
                </div>

                <div class="grid gap-2 sm:grid-cols-2">
                  <select
                    value={preEditPresets[ep.id] ?? ''}
                    onchange={(e) => {
                      preEditPresets[ep.id] = (e.currentTarget as HTMLSelectElement).value;
                    }}
                    aria-label="Preset de edição para este vídeo"
                    class="rounded-xl px-3 py-1.5 text-xs outline-none"
                    style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
                  >
                    <option value="">Edição: Padrão ({config.editing.game_editing_preset ?? config.editing.preset})</option>
                    <option value="none">Edição: Nenhuma (mais rápido)</option>
                    <option value="basic">Edição: Básica (áudio direto + AFK)</option>
                    <option value="polished">Edição: Polida</option>
                    <option value="ai_directed">Edição: Assistida por IA</option>
                  </select>
                  <input
                    value={preEditContexts[ep.id] ?? ep.user_context ?? ''}
                    oninput={(e) => {
                      preEditContexts[ep.id] = (e.currentTarget as HTMLInputElement).value;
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
                      (preEditPresets[ep.id] || null) as EditingPreset | null,
                      preEditContexts[ep.id] ?? null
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
            {:else if progressMap[ep.id] && (ep.state === 'processing' || ep.state === 'uploading')}
              <EpisodeProgressInspector
                episode={ep}
                progress={progressMap[ep.id]}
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
                    class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-semibold text-white"
                    style="background: var(--sr-accent)"
                  >
                    <CloudUpload size={12} />
                    {approvingId === ep.id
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

  <!-- Completed today (auto-clears next day) -->
  <div class="flex flex-col gap-3">
    <button
      type="button"
      onclick={() => (completedOpen = !completedOpen)}
      class="flex w-full cursor-pointer flex-wrap items-center justify-between gap-2 px-1 text-left"
      aria-expanded={completedOpen}
    >
      <div class="flex items-center gap-2.5">
        <CheckCircle2 size={15} style="color: var(--sr-success)" />
        <h2 class="sr-font-display text-sm font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
          {t.queue.completedToday}
        </h2>
        <span
          class="sr-font-mono rounded-full px-2 py-0.5 text-[11px] font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
        >
          {completedToday.length}
        </span>
      </div>
      <div class="flex items-center gap-2 text-[11px]" style="color: var(--sr-text-muted)">
        <span class="hidden sm:inline">{t.queue.completedTodayHint}</span>
        {#if completedOpen}
          <ChevronUp size={15} />
        {:else}
          <ChevronDown size={15} />
        {/if}
      </div>
    </button>

    {#if completedOpen}
      {#if completedToday.length === 0}
        <div
          class="rounded-2xl px-5 py-4 text-xs"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted)"
        >
          {t.queue.completedTodayEmpty}
        </div>
      {:else}
        <div class="grid gap-3 md:grid-cols-2">
          {#each completedToday as ep (ep.id)}
            <article class="sr-card flex flex-col justify-between gap-3 rounded-2xl p-4">
              <div class="flex items-start justify-between gap-2">
                <div class="min-w-0">
                  <div class="flex items-center gap-2">
                    <span class="sr-font-display truncate text-sm font-semibold">
                      {ep.title ?? ep.game_name ?? 'Episódio'}
                    </span>
                    <span
                      class="sr-font-mono shrink-0 rounded-full px-2 py-0.5 text-[10px]"
                      style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
                    >
                      #{String(ep.episode_number).padStart(2, '0')}
                    </span>
                  </div>
                  <div class="mt-1 flex flex-wrap items-center gap-2 text-[11px]" style="color: var(--sr-text-muted)">
                    <span
                      class="rounded-full px-2 py-0.5 text-[10px] font-semibold"
                      style={ep.destination === 'youtube'
                        ? 'background: var(--sr-accent-soft); color: var(--sr-accent);'
                        : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
                    >
                      {ep.destination === 'youtube' ? 'YouTube' : 'Local'}
                    </span>
                    {#if ep.completed_at}
                      <span class="sr-font-mono">{formatCompletedTime(ep.completed_at)}</span>
                    {/if}
                    {#if ep.duration_secs > 0}
                      <span>·</span>
                      <span class="sr-font-mono">{formatTimer(ep.duration_secs)}</span>
                    {/if}
                  </div>
                </div>
                <span
                  class="sr-font-display flex shrink-0 items-center gap-1 rounded-full px-2.5 py-0.5 text-[10px] font-semibold"
                  style="background: var(--sr-success-soft); color: var(--sr-success)"
                >
                  <CheckCircle2 size={11} />
                  {t.queue.done}
                </span>
              </div>

              <div class="flex flex-wrap items-center justify-end gap-1.5">
                {#if !ep.local_file_deleted}
                  <button
                    type="button"
                    onclick={() => void api.openEpisodeFile(ep.id, 'final')}
                    class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-semibold"
                    style="background: var(--sr-surface-high); color: var(--sr-text)"
                  >
                    <Play size={11} />
                    <span>Ver vídeo</span>
                  </button>
                  {#if ep.final_file_path && ep.final_file_path !== ep.source_file_path}
                    <button
                      type="button"
                      onclick={() => void api.openEpisodeFile(ep.id, 'source')}
                      class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-semibold"
                      style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
                    >
                      <Film size={11} />
                      <span>Bruto</span>
                    </button>
                  {/if}
                  <button
                    type="button"
                    onclick={() => void api.openEpisodeFile(ep.id, 'folder')}
                    class="sr-spring flex h-7 w-7 cursor-pointer items-center justify-center rounded-full"
                    style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
                    aria-label="Abrir pasta"
                    title="Abrir pasta"
                  >
                    <FolderOpen size={12} />
                  </button>
                {/if}
                {#if ep.youtube_video_id}
                  <button
                    type="button"
                    onclick={() => void copyCompletedLink(ep)}
                    class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-3 py-1 text-[11px] font-semibold"
                    style="background: var(--sr-surface-high); color: var(--sr-text)"
                  >
                    {#if copiedCompletedId === ep.id}
                      <Check size={11} style="color: var(--sr-success)" />
                      <span>Copiado</span>
                    {:else}
                      <Copy size={11} />
                      <span>Copiar link</span>
                    {/if}
                  </button>
                  <a
                    href={`https://youtu.be/${ep.youtube_video_id}`}
                    target="_blank"
                    rel="noreferrer"
                    aria-label="Abrir no YouTube"
                    class="sr-spring flex h-7 w-7 items-center justify-center rounded-full"
                    style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
                  >
                    <ExternalLink size={12} />
                  </a>
                {/if}
              </div>
            </article>
          {/each}
        </div>
      {/if}
    {/if}
  </div>

  <CancelConfirmModal
    open={cancelTarget != null}
    itemTitle={cancelTarget?.itemTitle ?? ''}
    stageLabel={cancelTarget?.stageLabel ?? ''}
    canDeleteFile={cancelTarget?.canDeleteFile ?? false}
    busy={cancelling}
    {t}
    onClose={() => {
      if (!cancelling) cancelTarget = null;
    }}
    onConfirm={confirmCancel}
  />
</section>
