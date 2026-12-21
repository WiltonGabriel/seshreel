<script lang="ts">
  import { AlertTriangle, Check } from 'lucide-svelte';
  import { onMount } from 'svelte';
  import { api, ApiError } from '../lib/api';
  import { cloneConfig, DEFAULT_CONFIG, defaultSystemPromptFor, isDefaultSystemPrompt } from '../lib/defaults';
  import { resolveLanguage, type LanguagePreference, type ResolvedLang, type TranslationDict } from '../lib/i18n';
  import type { AppConfig, SystemDiagnosticsInfo, ThemePreference } from '../lib/types';
  import AiProviderPanel from '../components/settings/AiProviderPanel.svelte';
  import AlertsSettingsTab from '../components/settings/AlertsSettingsTab.svelte';
  import ConfirmButton from '../components/common/ConfirmButton.svelte';
  import DestinationSettingsTab from '../components/settings/DestinationSettingsTab.svelte';
  import GeneralSettingsTab from '../components/settings/GeneralSettingsTab.svelte';
  import ObsSettingsTab from '../components/settings/ObsSettingsTab.svelte';
  import RecordingRulesTab from '../components/settings/RecordingRulesTab.svelte';
  import StudioEditingTab from '../components/settings/StudioEditingTab.svelte';
  import SystemSettingsTab from '../components/settings/SystemSettingsTab.svelte';

  interface Props {
    config: AppConfig;
    configRevision?: number;
    secretsConfigured: string[];
    theme: ThemePreference;
    langPref: LanguagePreference;
    resolvedLang: ResolvedLang;
    t: TranslationDict;
    initialTab?: string;
    onThemeChange: (t: ThemePreference) => void;
    onLanguageChange: (lang: LanguagePreference) => void;
    onSaved: (next: AppConfig, secretsConfigured: string[]) => void;
    onOpenWizard: () => void;
  }

  let {
    config,
    configRevision = 0,
    secretsConfigured,
    theme,
    langPref,
    resolvedLang,
    t,
    initialTab = 'Geral',
    onThemeChange,
    onLanguageChange,
    onSaved,
    onOpenWizard
  }: Props = $props();

  const validTabIds = ['Geral', 'OBS', 'Gravação', 'Estúdio', 'IA', 'Destino', 'Alertas', 'Sistema'];
  let activeTab = $state('Geral');
  let draft = $state<AppConfig>(cloneConfig(DEFAULT_CONFIG));
  let lastSyncedRevision = $state(-1);

  const tabDefs = $derived<{ id: string; label: string }[]>([
    { id: 'Geral', label: t.settings.tabs.general },
    ...(draft.mode === 'creator' ? [] : [{ id: 'OBS', label: t.settings.tabs.obs }]),
    { id: 'Gravação', label: t.settings.tabs.recording },
    { id: 'Estúdio', label: resolvedLang === 'en' ? 'Studio' : 'Estúdio' },
    { id: 'IA', label: t.settings.tabs.ai },
    { id: 'Destino', label: t.settings.tabs.destination },
    { id: 'Alertas', label: t.settings.tabs.alerts },
    { id: 'Sistema', label: t.settings.tabs.system }
  ]);

  let obsPassword = $state('');
  let aiApiKey = $state('');
  let webhookUrl = $state('');
  let launchArgsText = $state('');
  let installingFfmpeg = $state(false);
  let ffmpegNotice = $state<string | null>(null);
  let ffmpegError = $state<string | null>(null);
  let saving = $state(false);
  let notice = $state<string | null>(null);
  let saveError = $state<string | null>(null);
  let sysInfo = $state<SystemDiagnosticsInfo | null>(null);

  $effect(() => {
    if (initialTab && validTabIds.includes(initialTab)) {
      activeTab = initialTab;
    }
  });

  // Reset hidden OBS tab when switching to Creator-only mode.
  $effect(() => {
    if (draft.mode === 'creator' && activeTab === 'OBS') {
      activeTab = 'Geral';
    }
  });

  // Only resync draft when a fresh server config revision arrives (never wipe unsaved edits on language toggle).
  $effect(() => {
    if (configRevision !== lastSyncedRevision) {
      lastSyncedRevision = configRevision;
      draft = cloneConfig(config);
      launchArgsText = config.obs.launch_args.join(' ');
    }
  });

  onMount(async () => {
    try {
      sysInfo = await api.systemInfo();
    } catch {
      // ignore if unavailable
    }
  });

  function handleLanguageSelect(next: LanguagePreference) {
    onLanguageChange(next);
    draft.ui.language = next;
    if (isDefaultSystemPrompt(draft.ai.system_prompt)) {
      draft.ai.system_prompt = defaultSystemPromptFor(resolveLanguage(next));
    }
  }

  function num(val: unknown, fallback: number, min?: number, max?: number): number {
    const parsed = typeof val === 'number' && Number.isFinite(val) ? val : fallback;
    let out = parsed;
    if (min !== undefined) out = Math.max(min, out);
    if (max !== undefined) out = Math.min(max, out);
    return out;
  }

  function sanitizeConfigNumbers(cfg: AppConfig) {
    cfg.obs.port = Math.round(num(cfg.obs.port, 4455, 1, 65535));
    cfg.rules.split_interval_mins = Math.round(num(cfg.rules.split_interval_mins, 60, 0));
    cfg.rules.short_tail_merge_mins = Math.round(num(cfg.rules.short_tail_merge_mins, 15, 0));
    cfg.rules.min_session_discard_secs = Math.round(num(cfg.rules.min_session_discard_secs, 120, 0));
    cfg.rules.disk_guard_min_gb = Math.round(num(cfg.rules.disk_guard_min_gb, 10, 0));
    cfg.rules.max_app_storage_gb = Math.round(num(cfg.rules.max_app_storage_gb, 0, 0));
    cfg.rules.retention_days_after_upload = Math.round(num(cfg.rules.retention_days_after_upload, 0, 0));
    cfg.rules.watcher_poll_secs = Math.round(num(cfg.rules.watcher_poll_secs, 2, 1));
    cfg.rules.watcher_exit_debounce_secs = Math.round(num(cfg.rules.watcher_exit_debounce_secs, 5, 1));
    cfg.rules.smart_pause_cpu_threshold = Math.round(num(cfg.rules.smart_pause_cpu_threshold, 85, 0, 100));
    cfg.rules.upload_bandwidth_limit_mbps = Math.round(num(cfg.rules.upload_bandwidth_limit_mbps, 0, 0));
    cfg.destination.youtube_daily_quota_limit = Math.round(num(cfg.destination.youtube_daily_quota_limit, 8400, 1600, 10000));
    cfg.ai.cli_timeout_secs = Math.round(num(cfg.ai.cli_timeout_secs, 90, 10));
    cfg.ai.frame_count = Math.round(num(cfg.ai.frame_count, 12, 1, 30));
    cfg.ai.memory_episodes_count = Math.round(num(cfg.ai.memory_episodes_count, 5, 0, 20));
    cfg.editing.short_max_duration_secs = Math.round(num(cfg.editing.short_max_duration_secs, 180, 15, 600));
    cfg.editing.lower_third_duration_secs = Math.round(num(cfg.editing.lower_third_duration_secs, 6, 2, 30));
    cfg.editing.silence_noise_db = Math.round(num(cfg.editing.silence_noise_db, -35, -80, -5));
    cfg.editing.min_silence_secs = num(cfg.editing.min_silence_secs, 1.2, 0.2, 15);
  }

  async function handleInstallFfmpeg() {
    installingFfmpeg = true;
    ffmpegNotice = null;
    ffmpegError = null;
    try {
      const res = await api.installFfmpeg();
      ffmpegNotice = `FFmpeg pronto em ${res.bin_dir}`;
      sysInfo = await api.systemInfo();
    } catch (e) {
      if (e instanceof ApiError && e.payload) {
        ffmpegError = `${e.payload.root_cause} — ${e.payload.suggested_action}`;
      } else {
        ffmpegError = e instanceof Error ? e.message : 'Falha ao baixar FFmpeg.';
      }
    } finally {
      installingFfmpeg = false;
    }
  }

  async function save() {
    saving = true;
    notice = null;
    saveError = null;
    try {
      sanitizeConfigNumbers(draft);
      draft.obs.launch_args = launchArgsText
        .split(' ')
        .map((s) => s.trim())
        .filter(Boolean);
      draft.ui.theme = theme;
      draft.ui.language = langPref;
      const res = await api.saveSettings(draft, {
        obsPassword: obsPassword || undefined,
        aiApiKey: aiApiKey || undefined,
        webhookUrl: webhookUrl || undefined
      });
      obsPassword = '';
      aiApiKey = '';
      webhookUrl = '';
      onSaved(res.config, res.secrets_configured);
      notice = 'Salvo';
      setTimeout(() => (notice = null), 2200);
    } catch (e) {
      saveError = e instanceof Error ? e.message : 'Erro ao salvar ajustes.';
    } finally {
      saving = false;
    }
  }
</script>

<section class="anim-float-in flex flex-col gap-6">
  <div class="flex flex-wrap items-center justify-between gap-4">
    <h1 class="sr-font-display text-3xl font-bold tracking-tight">{t.settings.title}</h1>

    <div class="flex items-center gap-3">
      {#if notice}
        <span class="sr-font-display flex items-center gap-1.5 text-xs font-semibold" style="color: var(--sr-success)">
          <Check size={14} />
          {notice}
        </span>
      {/if}
      {#if saveError}
        <span class="sr-font-display flex items-center gap-1.5 text-xs font-semibold" style="color: var(--sr-error)">
          <AlertTriangle size={14} />
          {saveError}
        </span>
      {/if}
      <button
        type="button"
        onclick={save}
        disabled={saving}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-6 py-2.5 text-xs font-semibold text-white hover:-translate-y-0.5"
        style="background: var(--sr-accent); box-shadow: 0 10px 24px -8px var(--sr-accent-glow);"
      >
        {saving ? t.common.saving : t.common.save}
      </button>
    </div>
  </div>

  <!-- Category pills -->
  <div class="flex flex-wrap gap-1.5">
    {#each tabDefs as tabItem}
      <button
        type="button"
        onclick={() => (activeTab = tabItem.id)}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-4 py-2 text-xs font-semibold"
        style={activeTab === tabItem.id
          ? 'background: var(--sr-accent); color: #fff; box-shadow: 0 6px 18px -6px var(--sr-accent-glow);'
          : 'background: var(--sr-surface-low); color: var(--sr-text-muted); border: 1px solid var(--sr-border);'}
      >
        {tabItem.label}
      </button>
    {/each}
  </div>

  <div class="sr-glass flex flex-col gap-6 rounded-3xl p-7">
    {#if activeTab === 'Geral'}
      <GeneralSettingsTab
        bind:draft
        {theme}
        {langPref}
        {resolvedLang}
        {t}
        {sysInfo}
        {installingFfmpeg}
        {ffmpegNotice}
        {ffmpegError}
        {onThemeChange}
        onLanguageSelect={handleLanguageSelect}
        onInstallFfmpeg={handleInstallFfmpeg}
        {onOpenWizard}
        onAppliedModeDefaults={() => {
          notice = 'Padrões do modo aplicados (clique em Salvar).';
          setTimeout(() => (notice = null), 2600);
        }}
      />

    {:else if activeTab === 'OBS'}
      <ObsSettingsTab
        bind:draft
        bind:obsPassword
        bind:launchArgsText
        {secretsConfigured}
        {resolvedLang}
        {sysInfo}
      />

    {:else if activeTab === 'Gravação'}
      <RecordingRulesTab bind:draft />

    {:else if activeTab === 'Estúdio'}
      <StudioEditingTab bind:draft {resolvedLang} />

    {:else if activeTab === 'IA'}
      <AiProviderPanel bind:draft bind:aiApiKey {secretsConfigured} />

      <div class="grid gap-2 border-t pt-5" style="border-color: var(--sr-border)">
        <div class="flex items-center justify-between">
          <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
            {t.settings.systemPrompt} (Metadados)
          </span>
          <ConfirmButton
            label={t.common.resetDefault}
            confirmLabel="Restaurar?"
            danger={false}
            onConfirm={() => {
              draft.ai.system_prompt = defaultSystemPromptFor(resolvedLang);
            }}
            class="sr-spring sr-font-display cursor-pointer rounded-full px-3 py-1 text-[11px] font-semibold"
          />
        </div>
        <textarea
          bind:value={draft.ai.system_prompt}
          rows="7"
          class="sr-font-mono rounded-2xl px-4 py-3 text-xs leading-relaxed outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        ></textarea>
      </div>

    {:else if activeTab === 'Destino'}
      <DestinationSettingsTab bind:draft {t} />

    {:else if activeTab === 'Alertas'}
      <AlertsSettingsTab bind:draft bind:webhookUrl {secretsConfigured} />

    {:else if activeTab === 'Sistema'}
      <SystemSettingsTab
        {sysInfo}
        {installingFfmpeg}
        {ffmpegNotice}
        {ffmpegError}
        onInstallFfmpeg={handleInstallFfmpeg}
      />
    {/if}
  </div>
</section>
