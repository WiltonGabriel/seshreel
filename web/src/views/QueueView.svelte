<script lang="ts">
  import { CheckCircle2, HardDrive, PauseCircle } from 'lucide-svelte';
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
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
  import CompletedTodaySection from '../components/queue/CompletedTodaySection.svelte';
  import FinalizingRecordingCard from '../components/queue/FinalizingRecordingCard.svelte';
  import QueueEpisodeCard from '../components/queue/QueueEpisodeCard.svelte';
  import RecordingToggleBar from '../components/queue/RecordingToggleBar.svelte';
  import UnuploadedDiskVideosSection from '../components/queue/UnuploadedDiskVideosSection.svelte';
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

  let pausingId = $state<string | null>(null);
  let orphans = $state<RecoverableRecording[]>([]);
  let scanningOrphans = $state(false);
  let ignoredPaths = $state<string[]>([]);
  let togglingEnabled = $state(false);
  let cancelling = $state(false);
  let prevBusy = false;

  const IGNORED_STORAGE_KEY = 'seshreel_ignored_orphans_v1';
  const enabledAppsCount = $derived(games.filter((g) => g.enabled).length);
  const recordingEnabled = $derived(
    recording.recording_enabled ?? config.rules.recording_enabled ?? true
  );
  const visibleOrphans = $derived(
    orphans.filter((o) => !ignoredPaths.includes(o.file_path))
  );

  interface CancelTarget {
    kind: 'pending' | 'recording' | 'episode';
    episodeId?: string;
    itemTitle: string;
    stageLabel: string;
    canDeleteFile: boolean;
  }
  let cancelTarget = $state<CancelTarget | null>(null);

  $effect(() => {
    const busy = recording.active || recording.finalizing != null;
    if (prevBusy && !busy) {
      void scanOrphans();
    }
    prevBusy = busy;
  });

  async function handleTogglePause(id: string) {
    if (pausingId === id) return;
    pausingId = id;
    try {
      await onTogglePause(id);
    } finally {
      pausingId = null;
    }
  }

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
      orphans = await api.scanRecoverableRecordings();
    } catch {
      // non-fatal background scan
    } finally {
      scanningOrphans = false;
    }
  }

  async function sendOrphanToQueue(item: RecoverableRecording, gameId: number | null) {
    await api.importVideo({
      filePath: item.file_path,
      gameId,
      copyIntoImports: false
    });
    orphans = orphans.filter((o) => o.file_path !== item.file_path);
    onImported();
  }

  async function deleteDiskVideo(filePath: string) {
    await api.deleteRecoverableFile(filePath);
    orphans = orphans.filter((o) => o.file_path !== filePath);
  }

  async function mergeDiskVideos(
    filePaths: string[],
    gameId: number | null,
    deleteOriginals: boolean
  ) {
    await api.mergeRecoverableRecordings({ filePaths, gameId, deleteOriginals });
    orphans = orphans.filter((o) => !filePaths.includes(o.file_path));
    onImported();
  }

  function scrollToDiskVideos() {
    document.getElementById('disk-videos-section')?.scrollIntoView({ behavior: 'smooth' });
  }

  onMount(() => {
    loadIgnored();
    void scanOrphans();
  });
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

  {#if !recording.active && recording.finalizing}
    <FinalizingRecordingCard finalizing={recording.finalizing} />
  {/if}

  {#if !recording.active && !recording.finalizing}
    <VideoDropzone {games} {config} {onImported} />
  {/if}

  <!-- Pipeline cards -->
  <div class="flex flex-col gap-3">
    <div class="flex flex-wrap items-center justify-between gap-2 px-1">
      <div class="flex flex-wrap items-center gap-2.5">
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
        {#if visibleOrphans.length > 0}
          <button
            type="button"
            onclick={scrollToDiskVideos}
            class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[11px] font-semibold"
            style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
          >
            <HardDrive size={11} />
            {visibleOrphans.length} no disco
          </button>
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
          <QueueEpisodeCard
            episode={ep}
            {config}
            progress={progressMap[ep.id]}
            {t}
            {pausingId}
            onTogglePause={handleTogglePause}
            onRequestCancel={(targetEp, stageLabel) => {
              cancelTarget = {
                kind: 'episode',
                episodeId: targetEp.id,
                itemTitle: targetEp.title ?? targetEp.game_name ?? `Episódio #${String(targetEp.episode_number).padStart(2, '0')}`,
                stageLabel,
                canDeleteFile: true
              };
            }}
            {onOpenSource}
            {onOpenEdited}
            {onStartNow}
            {onSnooze}
            {onSkipEdit}
            {onApprove}
            {onRetry}
            {onPublishWithoutAi}
          />
        {/each}
      </div>
    {/if}
  </div>

  <!-- Calm collapsible disk recordings section below queue -->
  <UnuploadedDiskVideosSection
    items={visibleOrphans}
    {games}
    scanning={scanningOrphans}
    onRefresh={scanOrphans}
    onSendSingle={sendOrphanToQueue}
    onIgnore={ignoreOrphan}
    onOpenVideo={async (path) => {
      await api.openRecoverableFile(path);
    }}
    onDeleteVideo={deleteDiskVideo}
    onMerge={mergeDiskVideos}
  />

  <!-- Completed today (auto-clears next day) -->
  <CompletedTodaySection
    items={completedToday}
    {t}
    showAfkSummary={config.editing.show_afk_trim_summary ?? true}
  />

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
