<script lang="ts">
  import { Check, Copy, FolderOpen, Globe, Monitor, Moon, RotateCcw, Sun } from 'lucide-svelte';
  import { onMount } from 'svelte';
  import { api, ApiError } from '../lib/api';
  import {
    cloneConfig,
    DEFAULT_CONFIG,
    defaultCreatorPromptFor,
    defaultSystemPromptFor,
    isDefaultSystemPrompt
  } from '../lib/defaults';
  import { resolveLanguage, type LanguagePreference, type ResolvedLang, type TranslationDict } from '../lib/i18n';
  import type {
    AiTestResult,
    AppConfig,
    AudioDeviceInfo,
    ObsConnectionInfo,
    ObsSceneSetupResult,
    SystemDiagnosticsInfo,
    ThemePreference
  } from '../lib/types';
  import ToggleSwitch from '../components/ToggleSwitch.svelte';
  import DiagnosticsExportMenu from '../components/DiagnosticsExportMenu.svelte';
  import AiProviderPanel from '../components/settings/AiProviderPanel.svelte';
  import RecordingRulesTab from '../components/settings/RecordingRulesTab.svelte';
  import StudioEditingTab from '../components/settings/StudioEditingTab.svelte';
  import YoutubeAuthPanel from '../components/settings/YoutubeAuthPanel.svelte';

  interface Props {
    config: AppConfig;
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
  let audioDevices = $state<AudioDeviceInfo[]>([]);
  let loadingAudioDevices = $state(false);
  let audioDevicesLoadedOnce = $state(false);
  let testingNotif = $state(false);
  let notifNotice = $state<string | null>(null);
  let notifError = $state<string | null>(null);
  let installingFfmpeg = $state(false);
  let ffmpegNotice = $state<string | null>(null);
  let ffmpegError = $state<string | null>(null);

  async function handleTestNotification() {
    testingNotif = true;
    notifNotice = null;
    notifError = null;
    try {
      const res = await api.testNotification(draft.notifications, webhookUrl || undefined);
      notifNotice = res.message;
    } catch (e) {
      notifError = e instanceof Error ? e.message : 'Falha ao testar alerta.';
    } finally {
      testingNotif = false;
    }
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

  const obsCurrentMicLabel = $derived.by(() => {
    const cur = audioDevices.find((d) => d.is_obs_current);
    if (!cur) return null;
    if (cur.is_default) {
      return resolvedLang === 'en' ? 'System default' : 'Padrão do sistema';
    }
    return cur.label;
  });

  async function refreshAudioDevices() {
    loadingAudioDevices = true;
    try {
      audioDevices = await api.listAudioDevices();
    } catch {
      audioDevices = [{ id: 'default', label: 'default', is_default: true }];
    } finally {
      loadingAudioDevices = false;
      audioDevicesLoadedOnce = true;
    }
  }

  $effect(() => {
    if (activeTab === 'OBS' && !audioDevicesLoadedOnce && !loadingAudioDevices) {
      void refreshAudioDevices();
    }
  });
  let obsTest = $state<ObsConnectionInfo | null>(null);
  let obsError = $state<string | null>(null);
  let obsAction = $state<string | null>(null);
  let testing = $state(false);
  let sceneResult = $state<ObsSceneSetupResult | null>(null);
  let sceneError = $state<string | null>(null);
  let settingUpScene = $state(false);
  let aiTest = $state<AiTestResult | null>(null);
  let aiError = $state<string | null>(null);
  let aiAction = $state<string | null>(null);
  let testingAi = $state(false);
  let saving = $state(false);
  let notice = $state<string | null>(null);
  let sysInfo = $state<SystemDiagnosticsInfo | null>(null);
  let copiedSteam = $state(false);

  $effect(() => {
    if (initialTab && validTabIds.includes(initialTab)) {
      activeTab = initialTab;
    }
  });

  $effect(() => {
    draft = cloneConfig(config);
    launchArgsText = config.obs.launch_args.join(' ');
  });

  onMount(async () => {
    try {
      sysInfo = await api.systemInfo();
    } catch {
      // ignore if unavailable
    }
  });

  const themes = $derived<{ id: ThemePreference; label: string; icon: typeof Sun }[]>([
    { id: 'light', label: t.settings.light, icon: Sun },
    { id: 'dark', label: t.settings.dark, icon: Moon },
    { id: 'system', label: t.settings.system, icon: Monitor }
  ]);

  const langOptions = $derived<{ id: LanguagePreference; label: string }[]>([
    { id: 'auto', label: t.settings.langAuto },
    { id: 'pt-BR', label: 'Português' },
    { id: 'en', label: 'English' }
  ]);

  function handleLanguageSelect(next: LanguagePreference) {
    onLanguageChange(next);
    draft.ui.language = next;
    if (isDefaultSystemPrompt(draft.ai.system_prompt)) {
      draft.ai.system_prompt = defaultSystemPromptFor(resolveLanguage(next));
    }
  }

  function selectCliPreset(preset: 'agy' | 'claude' | 'custom') {
    draft.ai.cli_preset = preset;
    if (preset === 'agy') draft.ai.cli_command = 'agy -p';
    if (preset === 'claude') draft.ai.cli_command = 'claude -p';
  }

  function selectApiPreset(preset: string) {
    draft.ai.api_provider_preset = preset;
    if (preset === 'gemini') {
      draft.ai.api_base_url = 'https://generativelanguage.googleapis.com';
      draft.ai.api_model = 'gemini-2.5-flash';
    } else if (preset === 'openai') {
      draft.ai.api_base_url = 'https://api.openai.com/v1';
      draft.ai.api_model = 'gpt-4o-mini';
    } else if (preset === 'ollama') {
      draft.ai.api_base_url = 'http://127.0.0.1:11434/v1';
      draft.ai.api_model = 'llama3.2-vision';
    }
  }

  async function save() {
    saving = true;
    notice = null;
    try {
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
      notice = e instanceof Error ? e.message : 'Erro ao salvar';
    } finally {
      saving = false;
    }
  }

  async function testObs() {
    testing = true;
    obsTest = null;
    obsError = null;
    obsAction = null;
    try {
      obsTest = await api.testObs(draft.obs.host, Number(draft.obs.port), obsPassword);
    } catch (e) {
      if (e instanceof ApiError && e.payload) {
        obsError = e.payload.root_cause;
        obsAction = e.payload.suggested_action;
      } else {
        obsError = 'Falha ao conectar ao OBS.';
      }
    } finally {
      testing = false;
    }
  }

  async function testAi() {
    testingAi = true;
    aiTest = null;
    aiError = null;
    aiAction = null;
    try {
      aiTest = await api.testAi(draft.ai, aiApiKey || undefined);
    } catch (e) {
      if (e instanceof ApiError && e.payload) {
        aiError = e.payload.root_cause;
        aiAction = e.payload.suggested_action;
      } else {
        aiError = 'Falha ao testar IA.';
      }
    } finally {
      testingAi = false;
    }
  }

  async function setupObsScene() {
    settingUpScene = true;
    sceneResult = null;
    sceneError = null;
    try {
      sceneResult = await api.setupObsScene(draft.obs);
    } catch (e) {
      if (e instanceof ApiError && e.payload) {
        sceneError = `${e.payload.root_cause} — ${e.payload.suggested_action}`;
      } else {
        sceneError = 'Falha ao configurar cena no OBS.';
      }
    } finally {
      settingUpScene = false;
    }
  }

  function applyModeDefaults() {
    if (draft.mode === 'creator') {
      draft.ai.analyze_audio = true;
      draft.ai.system_prompt = defaultCreatorPromptFor(resolvedLang);
      draft.editing.preset = 'basic';
      draft.editing.short_max_duration_secs = 180;
      draft.editing.short_thumbnail_style = null;
      draft.thumbnail.style = 'editorial';
    } else {
      draft.ai.analyze_audio = false;
      draft.ai.system_prompt = defaultSystemPromptFor(resolvedLang);
      draft.editing.preset = 'none';
      draft.thumbnail.style = 'clean';
    }
    notice = 'Padrões do modo aplicados (clique em Salvar).';
    setTimeout(() => (notice = null), 2600);
  }

  async function pickDestinationFolder() {
    const picked = await api.pickDirectory();
    if (picked) {
      draft.destination.local_output_dir = picked;
    }
  }

  async function copySteamCmd() {
    await navigator.clipboard?.writeText('seshreel run --game "Nome do Jogo" -- %command%');
    copiedSteam = true;
    setTimeout(() => (copiedSteam = false), 1600);
  }

  async function handleExport() {
    try {
      await api.exportDiagnostics();
    } catch (e) {
      notice = e instanceof Error ? e.message : 'Falha ao exportar';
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
      <div class="grid gap-3">
        <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
          Modo de uso
        </span>
        <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
          {#each [
            { id: 'obs', label: 'Gravar Apps (OBS)', desc: 'Captura automática via OBS' },
            { id: 'creator', label: 'Criador (Upload)', desc: 'Arraste vídeos prontos (sem OBS)' },
            { id: 'both', label: 'Ambos', desc: 'OBS + upload direto' }
          ] as m}
            <button
              type="button"
              onclick={() => (draft.mode = m.id as AppConfig['mode'])}
              class="sr-spring sr-card flex cursor-pointer flex-col items-start gap-1 rounded-2xl p-4 text-left"
              style={draft.mode === m.id
                ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft);'
                : ''}
            >
              <span class="sr-font-display text-sm font-semibold">{m.label}</span>
              <span class="text-[11px]" style="color: var(--sr-text-muted)">{m.desc}</span>
            </button>
          {/each}
        </div>
        <div class="flex flex-wrap items-center justify-between gap-2 pt-1">
          <span class="text-[11px]" style="color: var(--sr-text-muted)">
            Trocar o modo nunca apaga suas credenciais do OBS, YouTube ou IA.
          </span>
          <button
            type="button"
            onclick={applyModeDefaults}
            class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-[11px] font-semibold"
            style="background: var(--sr-surface-high); color: var(--sr-text)"
          >
            Aplicar padrões recomendados deste modo
          </button>
        </div>
      </div>

      <div class="grid gap-3">
        <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
          {t.settings.theme}
        </span>
        <div class="grid grid-cols-3 gap-3">
          {#each themes as item}
            <button
              type="button"
              onclick={() => {
                onThemeChange(item.id);
                draft.ui.theme = item.id;
              }}
              class="sr-spring sr-card flex cursor-pointer flex-col items-center gap-2 rounded-2xl p-5"
              style={theme === item.id
                ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft); color: var(--sr-text);'
                : 'color: var(--sr-text-muted);'}
            >
              <item.icon size={20} />
              <span class="sr-font-display text-sm font-semibold">{item.label}</span>
            </button>
          {/each}
        </div>
      </div>

      <div class="grid gap-3">
        <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
          {t.settings.language}
        </span>
        <div class="grid grid-cols-3 gap-3">
          {#each langOptions as opt}
            <button
              type="button"
              onclick={() => handleLanguageSelect(opt.id)}
              class="sr-spring sr-card flex cursor-pointer flex-col items-center gap-2 rounded-2xl p-4"
              style={langPref === opt.id
                ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft); color: var(--sr-text);'
                : 'color: var(--sr-text-muted);'}
            >
              <Globe size={18} />
              <span class="sr-font-display text-sm font-semibold">{opt.label}</span>
            </button>
          {/each}
        </div>
      </div>

      <div class="grid gap-3 sm:grid-cols-2">
        <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
          <span class="text-sm">Minimizar para bandeja</span>
          <ToggleSwitch
            checked={draft.ui.minimize_to_tray}
            label="Minimizar para bandeja"
            onChange={(v) => (draft.ui.minimize_to_tray = v)}
          />
        </div>
        <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
          <span class="text-sm">Iniciar minimizado</span>
          <ToggleSwitch
            checked={draft.ui.start_minimized}
            label="Iniciar minimizado"
            onChange={(v) => (draft.ui.start_minimized = v)}
          />
        </div>
      </div>

      {#if sysInfo && (!sysInfo.ffmpeg_available || !sysInfo.ffprobe_available)}
        <div class="flex flex-wrap items-center justify-between gap-4 rounded-2xl p-5" style="background: var(--sr-warning-soft); border: 1px solid var(--sr-warning)">
          <span class="text-sm" style="color: var(--sr-warning)">FFmpeg / FFprobe ausente</span>
          <button
            type="button"
            onclick={handleInstallFfmpeg}
            disabled={installingFfmpeg}
            class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2.5 text-xs font-semibold text-white"
            style="background: var(--sr-accent)"
          >
            {installingFfmpeg ? 'Baixando…' : 'Baixar FFmpeg portátil'}
          </button>
        </div>
      {/if}
      {#if ffmpegNotice}
        <div class="rounded-2xl p-4 text-xs" style="background: var(--sr-success-soft); color: var(--sr-success)">
          {ffmpegNotice}
        </div>
      {/if}
      {#if ffmpegError}
        <div class="rounded-2xl p-4 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
          {ffmpegError}
        </div>
      {/if}

      <div class="flex flex-wrap items-center justify-between gap-4 rounded-2xl p-5" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
        <div>
          <span class="sr-font-display block text-sm font-semibold">Setup inicial</span>
          <span class="text-xs" style="color: var(--sr-text-muted)">
            {draft.ui.wizard_completed ? 'Concluído' : 'Pendente'}
          </span>
        </div>
        <button
          type="button"
          onclick={onOpenWizard}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-2 rounded-full px-5 py-2.5 text-xs font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          <RotateCcw size={13} />
          <span>Refazer Setup</span>
        </button>
      </div>

      <div class="flex flex-col gap-2 rounded-2xl p-5" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
        <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
          Steam
        </span>
        <div class="flex flex-wrap items-center justify-between gap-3">
          <code class="sr-font-mono text-xs" style="color: var(--sr-text)">
            seshreel run --game "Nome do Jogo" -- %command%
          </code>
          <button
            type="button"
            onclick={copySteamCmd}
            class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-semibold"
            style="background: var(--sr-surface-high); color: var(--sr-text)"
          >
            <Copy size={12} />
            {copiedSteam ? 'Copiado' : 'Copiar'}
          </button>
        </div>
      </div>

    {:else if activeTab === 'OBS'}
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

      <div class="grid gap-4 sm:grid-cols-2">
        <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
          <span class="sr-font-display font-semibold">Cena dedicada</span>
          <input
            bind:value={draft.obs.capture_scene}
            placeholder="SeshReel"
            class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
          />
        </label>
        <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
          <span class="sr-font-display font-semibold">Modo de captura</span>
          <select
            bind:value={draft.obs.capture_mode}
            class="rounded-xl px-3.5 py-2.5 text-sm outline-none"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
          >
            <option value="auto">Automático (jogo/janela)</option>
            <option value="game_capture">Game Capture (Windows)</option>
            <option value="vkcapture">VKCapture (Linux)</option>
            <option value="window">Janela (PipeWire/X11)</option>
          </select>
        </label>
      </div>

      <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
        <span class="text-sm">{resolvedLang === 'en' ? 'Switch scene automatically when recording' : 'Trocar cena automaticamente ao gravar'}</span>
        <ToggleSwitch
          checked={draft.obs.auto_switch_scene}
          label={resolvedLang === 'en' ? 'Switch scene automatically' : 'Trocar cena automaticamente'}
          onChange={(v) => (draft.obs.auto_switch_scene = v)}
        />
      </div>

      <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
        <span class="text-sm">{resolvedLang === 'en' ? 'Auto-fit game scale to canvas' : 'Autoajustar escala ao canvas'}</span>
        <ToggleSwitch
          checked={draft.obs.auto_fit_canvas}
          label={resolvedLang === 'en' ? 'Auto-fit game scale to canvas' : 'Autoajustar escala ao canvas'}
          onChange={(v) => (draft.obs.auto_fit_canvas = v)}
        />
      </div>

      <div class="flex flex-col gap-3 rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
        <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
          {resolvedLang === 'en' ? 'Audio' : 'Áudio'}
        </span>

        <div class="grid grid-cols-2 gap-2">
          <button
            type="button"
            onclick={() => (draft.obs.audio_mode = 'game_only')}
            class="sr-spring sr-font-display cursor-pointer rounded-xl px-4 py-2.5 text-xs font-semibold"
            style={draft.obs.audio_mode !== 'desktop'
              ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent); color: var(--sr-text);'
              : 'background: var(--sr-surface-high); border: 1px solid transparent; color: var(--sr-text-muted);'}
          >
            {resolvedLang === 'en' ? 'Game only' : 'Só o jogo'}
          </button>
          <button
            type="button"
            onclick={() => (draft.obs.audio_mode = 'desktop')}
            class="sr-spring sr-font-display cursor-pointer rounded-xl px-4 py-2.5 text-xs font-semibold"
            style={draft.obs.audio_mode === 'desktop'
              ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent); color: var(--sr-text);'
              : 'background: var(--sr-surface-high); border: 1px solid transparent; color: var(--sr-text-muted);'}
          >
            {resolvedLang === 'en' ? 'Full system' : 'Sistema inteiro'}
          </button>
        </div>

        <div class="flex items-center justify-between pt-1">
          <span class="text-sm">{resolvedLang === 'en' ? 'Capture microphone' : 'Capturar microfone'}</span>
          <ToggleSwitch
            checked={draft.obs.record_microphone}
            label={resolvedLang === 'en' ? 'Capture microphone' : 'Capturar microfone'}
            onChange={(v) => {
              draft.obs.record_microphone = v;
              if (v && audioDevices.length === 0) {
                void refreshAudioDevices();
              }
            }}
          />
        </div>

        {#if draft.obs.record_microphone}
          <div class="flex items-end gap-2">
            <label class="grid flex-1 gap-1.5 text-xs" style="color: var(--sr-text-muted)">
              <span class="sr-font-display font-semibold">{resolvedLang === 'en' ? 'Microphone' : 'Microfone'}</span>
              <select
                value={draft.obs.microphone_device ?? ''}
                onchange={(e) => {
                  const val = (e.currentTarget as HTMLSelectElement).value;
                  draft.obs.microphone_device = val === '' ? null : val;
                }}
                class="rounded-xl px-3.5 py-2.5 text-sm outline-none"
                style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
              >
                <option value="">
                  {resolvedLang === 'en' ? 'Mirror from OBS' : 'Espelhar do OBS'}{obsCurrentMicLabel ? ` · ${obsCurrentMicLabel}` : ''}
                </option>
                <option value="default">{resolvedLang === 'en' ? 'System default' : 'Padrão do sistema'}</option>
                {#each audioDevices.filter((d) => !d.is_default) as dev}
                  <option value={dev.id}>{dev.label}</option>
                {/each}
              </select>
            </label>
            <button
              type="button"
              onclick={refreshAudioDevices}
              disabled={loadingAudioDevices}
              aria-label={resolvedLang === 'en' ? 'Refresh microphones' : 'Atualizar microfones'}
              class="sr-spring flex h-10 w-10 shrink-0 cursor-pointer items-center justify-center rounded-xl"
              style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text-muted)"
            >
              <RotateCcw size={14} class={loadingAudioDevices ? 'animate-spin' : ''} />
            </button>
          </div>
        {/if}
      </div>

      <div class="flex flex-wrap items-center gap-3">
        <button
          type="button"
          onclick={testObs}
          disabled={testing}
          class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2 text-xs font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          {testing ? 'Testando…' : 'Testar'}
        </button>
        <button
          type="button"
          onclick={setupObsScene}
          disabled={settingUpScene}
          class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2 text-xs font-semibold text-white"
          style="background: var(--sr-accent)"
        >
          {settingUpScene ? 'Configurando…' : 'Configurar cena'}
        </button>
        {#if obsTest}
          <span class="text-xs font-semibold" style="color: var(--sr-success)">
            OBS {obsTest.obs_version} · WS {obsTest.websocket_version}
          </span>
        {/if}
      </div>

      {#if sceneResult}
        <div class="rounded-2xl p-4 text-xs" style="background: var(--sr-success-soft); color: var(--sr-success)">
          <p class="font-semibold">
            Cena "{sceneResult.scene_name}" pronta com fonte "{sceneResult.source_name}" ({sceneResult.capture_kind}).
          </p>
          {#if sceneResult.note}<p class="mt-1 opacity-90">{sceneResult.note}</p>{/if}
        </div>
      {/if}

      {#if sceneError}
        <div class="rounded-2xl p-4 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
          {sceneError}
        </div>
      {/if}

      {#if obsError}
        <div class="rounded-2xl p-4 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
          <p class="font-semibold">{obsError}</p>
          {#if obsAction}<p class="mt-1 opacity-90">{obsAction}</p>{/if}
        </div>
      {/if}

    {:else if activeTab === 'Gravação'}
      <RecordingRulesTab bind:draft />

    {:else if activeTab === 'Estúdio'}
      <StudioEditingTab bind:draft {resolvedLang} />

    {:else if activeTab === 'IA'}
      <AiProviderPanel bind:draft bind:aiApiKey {secretsConfigured} />

      <!-- Editable Metadata System Prompt -->
      <div class="grid gap-2 border-t pt-5" style="border-color: var(--sr-border)">
        <div class="flex items-center justify-between">
          <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
            {t.settings.systemPrompt} (Metadados)
          </span>
          <button
            type="button"
            onclick={() => (draft.ai.system_prompt = defaultSystemPromptFor(resolvedLang))}
            class="sr-spring sr-font-display cursor-pointer rounded-full px-3 py-1 text-[11px] font-semibold"
            style="background: var(--sr-surface-high); color: var(--sr-text)"
          >
            {t.common.resetDefault}
          </button>
        </div>
        <textarea
          bind:value={draft.ai.system_prompt}
          rows="7"
          class="sr-font-mono rounded-2xl px-4 py-3 text-xs leading-relaxed outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        ></textarea>
      </div>

    {:else if activeTab === 'Destino'}
      <div class="grid grid-cols-2 gap-3">
        <button
          type="button"
          onclick={() => (draft.destination.mode = 'local')}
          class="sr-spring sr-card cursor-pointer rounded-2xl p-4 text-left"
          style={draft.destination.mode === 'local' ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft);' : ''}
        >
          <span class="sr-font-display text-sm font-semibold">Local</span>
        </button>
        <button
          type="button"
          onclick={() => (draft.destination.mode = 'youtube')}
          class="sr-spring sr-card cursor-pointer rounded-2xl p-4 text-left"
          style={draft.destination.mode === 'youtube' ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft);' : ''}
        >
          <span class="sr-font-display text-sm font-semibold">YouTube</span>
        </button>
      </div>

      {#if draft.destination.mode === 'local'}
        <div class="grid gap-4 sm:grid-cols-2">
          <div class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
            <span class="sr-font-display font-semibold">{t.settings.folder}</span>
            <div class="flex gap-2">
              <input
                bind:value={draft.destination.local_output_dir}
                placeholder="~/Videos/SeshReel"
                class="sr-font-mono min-w-0 flex-1 rounded-xl px-3.5 py-2.5 text-sm outline-none"
                style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
              />
              <button
                type="button"
                onclick={pickDestinationFolder}
                class="sr-spring sr-font-display flex shrink-0 cursor-pointer items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold"
                style="background: var(--sr-surface-high); color: var(--sr-text)"
              >
                <FolderOpen size={14} />
                <span>{t.common.choose}</span>
              </button>
            </div>
          </div>
          <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
            <span class="sr-font-display font-semibold">{t.settings.nameTemplate}</span>
            <input
              bind:value={draft.destination.local_filename_template}
              class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
              style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
            />
          </label>
        </div>
      {:else}
        <YoutubeAuthPanel bind:draft />
      {/if}

    {:else if activeTab === 'Alertas'}
      <div class="grid gap-3 sm:grid-cols-2">
        <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
          <span class="text-sm">Notificações desktop</span>
          <ToggleSwitch
            checked={draft.notifications.desktop_enabled}
            label="Notificações desktop"
            onChange={(v) => (draft.notifications.desktop_enabled = v)}
          />
        </div>
        <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low)">
          <span class="text-sm">Webhook</span>
          <ToggleSwitch
            checked={draft.notifications.webhook_enabled}
            label="Webhook"
            onChange={(v) => (draft.notifications.webhook_enabled = v)}
          />
        </div>
      </div>

      {#if draft.notifications.webhook_enabled}
        <div class="grid gap-4 sm:grid-cols-3">
          <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
            <span class="sr-font-display font-semibold">Tipo</span>
            <select
              bind:value={draft.notifications.webhook_kind}
              class="rounded-xl px-3.5 py-2.5 text-sm outline-none"
              style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
            >
              <option value="discord">Discord</option>
              <option value="ntfy">ntfy</option>
            </select>
          </label>
          <label class="grid gap-1.5 text-xs sm:col-span-2" style="color: var(--sr-text-muted)">
            <div class="flex items-center justify-between">
              <span class="sr-font-display font-semibold">URL do Webhook</span>
              {#if secretsConfigured.includes('webhook_url')}
                <span class="text-[11px]" style="color: var(--sr-success)">Salva no cofre</span>
              {/if}
            </div>
            <input
              type="password"
              bind:value={webhookUrl}
              placeholder="https://..."
              class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
              style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
            />
          </label>
        </div>
      {/if}

      <div class="flex flex-wrap items-center gap-3">
        <button
          type="button"
          onclick={handleTestNotification}
          disabled={testingNotif}
          class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2 text-xs font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          {testingNotif ? 'Testando…' : 'Testar'}
        </button>
        {#if notifNotice}
          <span class="text-xs font-semibold" style="color: var(--sr-success)">{notifNotice}</span>
        {/if}
      </div>
      {#if notifError}
        <div class="rounded-2xl p-4 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
          {notifError}
        </div>
      {/if}

    {:else if activeTab === 'Sistema'}
      <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <div class="rounded-2xl p-4" style="background: var(--sr-surface-low)">
          <span class="block text-xs" style="color: var(--sr-text-muted)">Versão</span>
          <span class="sr-font-mono text-lg font-semibold">v{sysInfo?.version ?? '0.1.0'}</span>
        </div>
        <div class="rounded-2xl p-4" style="background: var(--sr-surface-low)">
          <span class="block text-xs" style="color: var(--sr-text-muted)">Plataforma</span>
          <span class="sr-font-mono text-sm font-semibold">{sysInfo ? `${sysInfo.os} / ${sysInfo.arch}` : '--'}</span>
        </div>
        <div class="rounded-2xl p-4" style="background: var(--sr-surface-low)">
          <span class="block text-xs" style="color: var(--sr-text-muted)">FFmpeg</span>
          <span class="sr-font-display text-sm font-semibold" style="color: {sysInfo?.ffmpeg_available ? 'var(--sr-success)' : 'var(--sr-warning)'}">
            {sysInfo?.ffmpeg_available ? 'Detectado' : 'Ausente'}
          </span>
        </div>
        <div class="rounded-2xl p-4" style="background: var(--sr-surface-low)">
          <span class="block text-xs" style="color: var(--sr-text-muted)">FFprobe</span>
          <span class="sr-font-display text-sm font-semibold" style="color: {sysInfo?.ffprobe_available ? 'var(--sr-success)' : 'var(--sr-warning)'}">
            {sysInfo?.ffprobe_available ? 'Detectado' : 'Ausente'}
          </span>
        </div>
      </div>

      {#if sysInfo}
        <div class="grid gap-3 sm:grid-cols-2">
          <div class="rounded-2xl p-4" style="background: var(--sr-surface-low)">
            <span class="block text-xs" style="color: var(--sr-text-muted)">Dados</span>
            <span class="sr-font-mono mt-1 block break-all text-xs">{sysInfo.data_dir}</span>
          </div>
          <div class="rounded-2xl p-4" style="background: var(--sr-surface-low)">
            <span class="block text-xs" style="color: var(--sr-text-muted)">Logs</span>
            <span class="sr-font-mono mt-1 block break-all text-xs">{sysInfo.logs_dir}</span>
          </div>
        </div>
      {/if}

      {#if sysInfo && (!sysInfo.ffmpeg_available || !sysInfo.ffprobe_available)}
        <div class="flex flex-wrap items-center justify-between gap-4 rounded-2xl p-5" style="background: var(--sr-warning-soft); border: 1px solid var(--sr-warning)">
          <span class="text-sm" style="color: var(--sr-warning)">FFmpeg / FFprobe ausente</span>
          <button
            type="button"
            onclick={handleInstallFfmpeg}
            disabled={installingFfmpeg}
            class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2.5 text-xs font-semibold text-white"
            style="background: var(--sr-accent)"
          >
            {installingFfmpeg ? 'Baixando…' : 'Baixar FFmpeg portátil'}
          </button>
        </div>
      {/if}
      {#if ffmpegNotice}
        <div class="rounded-2xl p-4 text-xs" style="background: var(--sr-success-soft); color: var(--sr-success)">
          {ffmpegNotice}
        </div>
      {/if}
      {#if ffmpegError}
        <div class="rounded-2xl p-4 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
          {ffmpegError}
        </div>
      {/if}

      <div class="flex flex-wrap items-center justify-between gap-4 rounded-2xl p-5" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
        <span class="text-sm">Pacote sanitizado sem tokens ou senhas</span>
        <DiagnosticsExportMenu />
      </div>
    {/if}
  </div>
</section>
