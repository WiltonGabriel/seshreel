<script lang="ts">
  import { onMount } from 'svelte';
  import { AlertTriangle, X } from 'lucide-svelte';
  import { api, formatTimer, subscribeLogs } from './lib/api';
  import {
    cloneConfig,
    DEFAULT_CONFIG,
    defaultSystemPromptFor,
    isDefaultSystemPrompt
  } from './lib/defaults';
  import {
    DICT,
    loadInitialLanguage,
    resolveLanguage,
    saveLanguagePreference,
    type LanguagePreference
  } from './lib/i18n';
  import { applyTheme, loadInitialTheme } from './lib/theme';
  import type {
    AppConfig,
    AppStorageStatus,
    DailyQuotaSummary,
    DiskStatus,
    Episode,
    EpisodeLiveProgress,
    Game,
    LiveRecordingStatus,
    LogEvent,
    NavTab,
    SmartPauseStatus,
    ThemePreference
  } from './lib/types';
  import BottomDock from './components/common/BottomDock.svelte';
  import GlobalRecordingBanner from './components/common/GlobalRecordingBanner.svelte';
  import QueueView from './views/QueueView.svelte';
  import GamesView from './views/GamesView.svelte';
  import QuotaView from './views/QuotaView.svelte';
  import HistoryView from './views/HistoryView.svelte';
  import LogsView from './views/LogsView.svelte';
  import SettingsView from './views/SettingsView.svelte';
  import WizardView from './views/WizardView.svelte';

  let activeTab = $state<NavTab>('fila');
  let settingsSubTab = $state<string>('Geral');
  let theme = $state<ThemePreference>(loadInitialTheme());
  let langPref = $state<LanguagePreference>(loadInitialLanguage());
  let wizardChecked = $state(false);
  let actionError = $state<string | null>(null);
  let configRevision = $state(0);

  const resolvedLang = $derived(resolveLanguage(langPref));
  const t = $derived(DICT[resolvedLang]);

  let obsConnected = $state(false);
  let disk = $state<DiskStatus | null>(null);
  let appStorage = $state<AppStorageStatus | null>(null);
  let recording = $state<LiveRecordingStatus>({
    active: false,
    recording_enabled: true,
    session_id: null,
    game_id: null,
    game_name: null,
    episode_number: null,
    trigger_mode: null,
    started_at: null,
    elapsed_secs: 0,
    next_split_in_secs: null,
    current_file: null,
    split_supported: true,
    obs_connected: false
  });
  let queueItems = $state<Episode[]>([]);
  let completedToday = $state<Episode[]>([]);
  let progressMap = $state<Record<string, EpisodeLiveProgress>>({});
  let smartPause = $state<SmartPauseStatus | null>(null);
  let games = $state<Game[]>([]);
  let historyItems = $state<Episode[]>([]);
  let quota = $state<DailyQuotaSummary | null>(null);
  let logs = $state<LogEvent[]>([]);
  let config = $state<AppConfig>(cloneConfig(DEFAULT_CONFIG));
  let secretsConfigured = $state<string[]>([]);

  const SEEN_ERR_KEY = 'seshreel-last-seen-error-id';
  let lastSeenErrorId = $state(
    Number(typeof localStorage !== 'undefined' ? localStorage.getItem(SEEN_ERR_KEY) ?? '0' : '0') || 0
  );

  const errorCount = $derived(
    logs.filter((l) => l.level === 'error' && l.id > lastSeenErrorId).length
  );

  function markErrorsSeen() {
    const maxId = logs.reduce((acc, l) => (l.level === 'error' && l.id > acc ? l.id : acc), lastSeenErrorId);
    if (maxId > lastSeenErrorId) {
      lastSeenErrorId = maxId;
      try {
        localStorage.setItem(SEEN_ERR_KEY, String(maxId));
      } catch {
        // ignore storage errors
      }
    }
  }

  $effect(() => {
    if (recording.active) {
      document.title = `● REC ${formatTimer(recording.elapsed_secs)} · ${recording.game_name ?? 'Gravando'} - SeshReel`;
    } else if (recording.finalizing) {
      const label = recording.finalizing.stage === 'merging' ? 'Unindo partes' : 'Finalizando';
      document.title = `${label} - SeshReel`;
    } else {
      document.title = 'SeshReel';
    }
  });

  $effect(() => {
    if (activeTab === 'logs') {
      markErrorsSeen();
    } else if (activeTab === 'historico' || activeTab === 'cota') {
      void refreshHistoryAndQuota();
    }
  });

  function setTheme(next: ThemePreference) {
    theme = next;
    applyTheme(next);
  }

  function setLanguage(next: LanguagePreference) {
    langPref = next;
    saveLanguagePreference(next);
    // Do NOT bump configRevision here so SettingsView keeps unsaved draft fields intact.
    config = {
      ...config,
      ai: isDefaultSystemPrompt(config.ai.system_prompt)
        ? { ...config.ai, system_prompt: defaultSystemPromptFor(resolveLanguage(next)) }
        : config.ai,
      ui: { ...config.ui, language: next }
    };
  }

  async function refreshHistoryAndQuota() {
    const [hist, qta] = await Promise.allSettled([api.history(), api.quota()]);
    if (hist.status === 'fulfilled') historyItems = hist.value;
    if (qta.status === 'fulfilled') quota = qta.value;
  }

  async function refreshAll() {
    const [h, q, g, hist, qta, lg, cfg] = await Promise.allSettled([
      api.health(),
      api.queue(),
      api.listGames(),
      api.history(),
      api.quota(),
      api.logs({ limit: 150 }),
      api.getSettings()
    ]);

    if (h.status === 'fulfilled') {
      obsConnected = h.value.obs_connected;
      disk = h.value.disk;
      appStorage = h.value.app_storage ?? null;
    }
    if (q.status === 'fulfilled') {
      recording = q.value.recording;
      queueItems = q.value.items;
      completedToday = q.value.completed_today ?? [];
      progressMap = q.value.progress ?? {};
      smartPause = q.value.smart_pause ?? null;
    }
    if (g.status === 'fulfilled') games = g.value;
    if (hist.status === 'fulfilled') historyItems = hist.value;
    if (qta.status === 'fulfilled') quota = qta.value;
    if (lg.status === 'fulfilled') logs = lg.value;
    if (cfg.status === 'fulfilled') {
      const loaded = cfg.value.config;
      if (!wizardChecked) {
        wizardChecked = true;
        if (loaded.ui.theme) {
          setTheme(loaded.ui.theme);
        }
        if (loaded.ui.language) {
          langPref = loaded.ui.language;
          saveLanguagePreference(loaded.ui.language);
        }
        if (isDefaultSystemPrompt(loaded.ai.system_prompt)) {
          loaded.ai.system_prompt = defaultSystemPromptFor(
            resolveLanguage(loaded.ui.language ?? langPref)
          );
        }
        if (!loaded.ui.wizard_completed) {
          activeTab = 'wizard';
        }
      }
      config = loaded;
      secretsConfigured = cfg.value.secrets_configured;
      configRevision += 1;
    }
  }

  async function runAction(fn: () => Promise<void>) {
    actionError = null;
    try {
      await fn();
    } catch (e) {
      actionError = e instanceof Error ? e.message : 'Erro ao executar ação.';
    }
  }

  async function stopRecording() {
    await runAction(async () => {
      await api.stopRecording();
      await refreshAll();
    });
  }

  async function cancelRecording(deleteFile: boolean) {
    await runAction(async () => {
      await api.cancelRecording(deleteFile);
      await refreshAll();
    });
  }

  async function toggleRecordingEnabled(enabled: boolean) {
    await runAction(async () => {
      await api.setRecordingEnabled(enabled);
      recording = { ...recording, recording_enabled: enabled };
      config = { ...config, rules: { ...config.rules, recording_enabled: enabled } };
      if (activeTab !== 'ajustes') {
        configRevision += 1;
      }
      await refreshAll();
    });
  }

  async function skipWizard() {
    const next = cloneConfig(config);
    next.ui.wizard_completed = true;
    try {
      await api.saveSettings(next);
      config = next;
      configRevision += 1;
    } catch {
      // ignore save errors on skip
    }
    activeTab = 'fila';
  }

  function openSettings(subTab = 'Geral') {
    settingsSubTab = subTab;
    activeTab = 'ajustes';
  }

  let liveFallbackSeq = 1;

  onMount(() => {
    applyTheme(theme);
    void refreshAll();

    const unsubscribeLogs = subscribeLogs((event) => {
      const normalized: LogEvent =
        event.id && event.id > 0
          ? event
          : { ...event, id: Date.now() * 100 + (liveFallbackSeq++ % 100) };
      if (logs.some((l) => l.id === normalized.id && l.timestamp === normalized.timestamp)) {
        return;
      }
      logs = [normalized, ...logs].slice(0, 300);
    });

    const interval = setInterval(() => {
      void (async () => {
        try {
          const prevQueueLen = queueItems.length;
          const [h, q] = await Promise.all([api.health(), api.queue()]);
          obsConnected = h.obs_connected;
          disk = h.disk;
          appStorage = h.app_storage ?? null;
          recording = q.recording;
          if (
            activeTab !== 'ajustes' &&
            typeof q.recording.recording_enabled === 'boolean' &&
            config.rules.recording_enabled !== q.recording.recording_enabled
          ) {
            config = {
              ...config,
              rules: { ...config.rules, recording_enabled: q.recording.recording_enabled }
            };
          }
          queueItems = q.items;
          completedToday = q.completed_today ?? [];
          progressMap = q.progress ?? {};
          smartPause = q.smart_pause ?? null;
          if (q.items.length < prevQueueLen) {
            void refreshHistoryAndQuota();
          }
        } catch {
          // ignore transient poll failures
        }
      })();
    }, 2000);

    return () => {
      unsubscribeLogs();
      clearInterval(interval);
    };
  });
</script>

<div class="sr-ambient-canvas flex min-h-screen flex-col">
  {#if activeTab === 'wizard'}
    <main class="flex-1">
      <WizardView
        {config}
        {secretsConfigured}
        onComplete={(next) => {
          config = next;
          configRevision += 1;
          activeTab = 'fila';
          void refreshAll();
        }}
        onSkip={skipWizard}
      />
    </main>
  {:else}
    <main class="mx-auto w-full max-w-6xl flex-1 px-6 pt-8 pb-28">
      {#if activeTab !== 'fila'}
        <GlobalRecordingBanner
          {recording}
          onGoToQueue={() => (activeTab = 'fila')}
          onStop={stopRecording}
        />
      {/if}

      {#if actionError}
        <div
          class="mb-4 flex items-center justify-between gap-3 rounded-2xl px-4 py-3 text-xs"
          style="background: var(--sr-error-soft); border: 1px solid var(--sr-error); color: var(--sr-error)"
        >
          <span class="flex items-center gap-2 font-medium">
            <AlertTriangle size={14} />
            {actionError}
          </span>
          <button
            type="button"
            onclick={() => (actionError = null)}
            class="cursor-pointer opacity-80 hover:opacity-100"
            aria-label="Fechar erro"
          >
            <X size={14} />
          </button>
        </div>
      {/if}

      {#if activeTab === 'fila'}
        <QueueView
          {recording}
          {obsConnected}
          {games}
          {config}
          items={queueItems}
          {completedToday}
          {progressMap}
          {smartPause}
          {t}
          onStop={stopRecording}
          onCancelRecording={cancelRecording}
          onToggleRecordingEnabled={toggleRecordingEnabled}
          onRetry={(id) =>
            runAction(async () => {
              await api.retryEpisode(id);
              await refreshAll();
            })}
          onPublishWithoutAi={(id) =>
            runAction(async () => {
              await api.publishWithoutAi(id);
              await refreshAll();
            })}
          onApprove={(id, title, description) =>
            runAction(async () => {
              await api.approveEpisode(id, title, description);
              await refreshAll();
            })}
          onStartNow={(id, preset, ctx) =>
            runAction(async () => {
              await api.startEpisodeNow(id, preset, ctx);
              await refreshAll();
            })}
          onSnooze={(id, secs) =>
            runAction(async () => {
              await api.snoozeEpisode(id, secs);
              await refreshAll();
            })}
          onSkipEdit={(id) =>
            runAction(async () => {
              await api.skipEpisodeEdit(id);
              await refreshAll();
            })}
          onTogglePause={(id) =>
            runAction(async () => {
              await api.toggleEpisodePause(id);
              await refreshAll();
            })}
          onDiscard={(id, deleteFile) =>
            runAction(async () => {
              await api.discardEpisode(id, deleteFile);
              await refreshAll();
            })}
          onOpenSource={(id) =>
            runAction(async () => {
              await api.openEpisodeFile(id, 'source');
            })}
          onOpenEdited={(id) =>
            runAction(async () => {
              await api.openEpisodeFile(id, 'edited');
            })}
          onOpenGames={() => (activeTab = 'jogos')}
          onImported={() => void refreshAll()}
        />
      {:else if activeTab === 'jogos'}
        <GamesView {games} {recording} appMode={config.mode} {t} onRefresh={refreshAll} />
      {:else if activeTab === 'cota'}
        <QuotaView
          {quota}
          {disk}
          {appStorage}
          {config}
          {t}
          onOpenSettings={openSettings}
          onRefresh={() => void refreshAll()}
        />
      {:else if activeTab === 'historico'}
        <HistoryView items={historyItems} {t} />
      {:else if activeTab === 'logs'}
        <LogsView
          {logs}
          {t}
          onCleared={() => {
            logs = [];
          }}
        />
      {:else if activeTab === 'ajustes'}
        <SettingsView
          {config}
          {configRevision}
          {secretsConfigured}
          {theme}
          {langPref}
          {resolvedLang}
          {t}
          initialTab={settingsSubTab}
          onThemeChange={setTheme}
          onLanguageChange={setLanguage}
          onSaved={(next, keys) => {
            config = next;
            secretsConfigured = keys;
            configRevision += 1;
            void refreshAll();
          }}
          onOpenWizard={() => (activeTab = 'wizard')}
        />
      {/if}
    </main>

    <BottomDock
      active={activeTab}
      appMode={config.mode}
      {t}
      {errorCount}
      isRecording={recording.active}
      isFinalizing={!recording.active && recording.finalizing != null}
      onSelect={(tab) => (activeTab = tab)}
    />
  {/if}
</div>
