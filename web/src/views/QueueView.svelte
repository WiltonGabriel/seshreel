<script lang="ts">
  import { AlertTriangle, CheckCircle2, Clock, CloudUpload, Film, FolderSearch, PauseCircle, Play, Sparkles, Square, Trash2 } from 'lucide-svelte';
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
  import ConfirmButton from '../components/common/ConfirmButton.svelte';
  import ReelLogo from '../components/common/ReelLogo.svelte';
  import EpisodeProgressInspector from '../components/queue/EpisodeProgressInspector.svelte';
  import VideoDropzone from '../components/queue/VideoDropzone.svelte';

  interface Props {
    recording: LiveRecordingStatus;
    obsConnected: boolean;
    games: Game[];
    config: AppConfig;
    items: Episode[];
    progressMap?: Record<string, EpisodeLiveProgress>;
    smartPause?: SmartPauseStatus | null;
    t: TranslationDict;
    onStop: () => void;
    onRetry: (id: string) => Promise<void>;
    onPublishWithoutAi: (id: string) => Promise<void>;
    onApprove: (id: string, title?: string, description?: string) => Promise<void>;
    onStartNow: (id: string, preset?: EditingPreset | null, userContext?: string | null) => Promise<void>;
    onSnooze: (id: string, secs?: number) => Promise<void>;
    onSkipEdit: (id: string) => Promise<void>;
    onTogglePause: (id: string) => Promise<void>;
    onDiscard: (id: string, deleteFile: boolean) => Promise<void>;
    onOpenSource: (id: string) => Promise<void>;
    onOpenGames: () => void;
    onImported: () => void;
  }

  let {
    recording,
    obsConnected,
    games,
    config,
    items,
    progressMap = {},
    smartPause = null,
    t,
    onStop,
    onRetry,
    onPublishWithoutAi,
    onApprove,
    onStartNow,
    onSnooze,
    onSkipEdit,
    onTogglePause,
    onDiscard,
    onOpenSource,
    onOpenGames,
    onImported
  }: Props = $props();

  let preEditPresets = $state<Record<string, string>>({});
  let preEditContexts = $state<Record<string, string>>({});

  const enabledAppsCount = $derived(games.filter((g) => g.enabled).length);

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

  const eqHeights = [0.45, 0.9, 0.65, 1, 0.5, 0.85, 0.4, 0.95, 0.6, 0.8];

  const splitProgress = $derived.by(() => {
    if (!recording.active || recording.next_split_in_secs == null) return 0;
    const total = Math.max(1, recording.elapsed_secs + recording.next_split_in_secs);
    return Math.min(1, recording.elapsed_secs / total);
  });

  const ringCirc = 2 * Math.PI * 24;
  const ringOffset = $derived(ringCirc * (1 - splitProgress));

  function stateLabel(ep: Episode): string {
    if (ep.substate === 'awaiting_edit_confirm') return 'Aguardando confirmação';
    if (ep.substate === 'waiting_edit') {
      const rem = progressMap[ep.id]?.wait_remaining_secs;
      return rem != null ? `Edição em ${rem}s` : 'Aguardando edição';
    }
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
                    Iniciar agora
                  </button>
                  <button
                    type="button"
                    onclick={() => void onOpenSource(ep.id)}
                    class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold"
                    style="background: var(--sr-surface-high); color: var(--sr-text)"
                  >
                    <Film size={12} />
                    Ver vídeo bruto
                  </button>
                  <button
                    type="button"
                    onclick={() => void onSnooze(ep.id, 60)}
                    class="sr-spring sr-font-display cursor-pointer rounded-full px-3 py-1.5 text-xs font-semibold"
                    style="background: var(--sr-surface-high); color: var(--sr-text)"
                  >
                    +1 min
                  </button>
                  <ConfirmButton
                    label="Descartar"
                    confirmLabel="Apagar vídeo?"
                    danger={true}
                    onConfirm={() => onDiscard(ep.id, true)}
                    class="sr-spring sr-font-display flex cursor-pointer items-center gap-1 rounded-full px-3 py-1.5 text-xs font-semibold"
                    style="background: var(--sr-error-soft); color: var(--sr-error)"
                  >
                    {#snippet icon()}
                      <Trash2 size={11} />
                    {/snippet}
                  </ConfirmButton>
                </div>
              </div>
            {:else if progressMap[ep.id] && (ep.state === 'processing' || ep.state === 'uploading')}
              <EpisodeProgressInspector
                episode={ep}
                progress={progressMap[ep.id]}
                {onTogglePause}
                {onSkipEdit}
                {onOpenSource}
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
