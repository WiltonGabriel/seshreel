<script lang="ts">
  import { RotateCcw } from 'lucide-svelte';
  import { api, ApiError } from '../../lib/api';
  import type { ResolvedLang } from '../../lib/i18n';
  import type {
    AppConfig,
    AudioDeviceInfo,
    ObsConnectionInfo,
    ObsSceneSetupResult,
    SystemDiagnosticsInfo,
    TestRecordingResult
  } from '../../lib/types';
  import ToggleSwitch from '../common/ToggleSwitch.svelte';

  interface Props {
    draft: AppConfig;
    obsPassword: string;
    launchArgsText: string;
    secretsConfigured: string[];
    resolvedLang: ResolvedLang;
    sysInfo?: SystemDiagnosticsInfo | null;
  }

  let {
    draft = $bindable(),
    obsPassword = $bindable(),
    launchArgsText = $bindable(),
    secretsConfigured,
    resolvedLang,
    sysInfo = null
  }: Props = $props();

  let audioDevices = $state<AudioDeviceInfo[]>([]);
  let loadingAudioDevices = $state(false);
  let audioDevicesLoadedOnce = $state(false);
  let obsTest = $state<ObsConnectionInfo | null>(null);
  let obsError = $state<string | null>(null);
  let obsErrorCode = $state<string | null>(null);
  let obsAction = $state<string | null>(null);
  let testing = $state(false);
  let sceneResult = $state<ObsSceneSetupResult | null>(null);
  let sceneError = $state<string | null>(null);
  let settingUpScene = $state(false);
  let testingRec = $state(false);
  let recTestResult = $state<TestRecordingResult | null>(null);
  let recTestError = $state<string | null>(null);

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
    if (!audioDevicesLoadedOnce && !loadingAudioDevices) {
      void refreshAudioDevices();
    }
  });

  async function testObs() {
    testing = true;
    obsTest = null;
    obsError = null;
    obsErrorCode = null;
    obsAction = null;
    try {
      obsTest = await api.testObs(draft.obs.host, Number(draft.obs.port), obsPassword);
    } catch (e) {
      if (e instanceof ApiError && e.payload) {
        obsError = e.payload.root_cause;
        obsErrorCode = e.payload.code;
        obsAction = e.payload.suggested_action;
      } else {
        obsError = 'Falha ao conectar ao OBS.';
      }
    } finally {
      testing = false;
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

  async function runTestRecording() {
    testingRec = true;
    recTestResult = null;
    recTestError = null;
    try {
      recTestResult = await api.testObsRecording();
    } catch (e) {
      if (e instanceof ApiError && e.payload) {
        recTestError = `${e.payload.root_cause} — ${e.payload.suggested_action}`;
      } else {
        recTestError = 'Falha ao executar teste de gravação (5s).';
      }
    } finally {
      testingRec = false;
    }
  }
</script>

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
      min="1"
      max="65535"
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

<div class="flex items-center justify-between gap-3 rounded-2xl p-4" style="background: var(--sr-surface-low)">
  <div class="min-w-0">
    <span class="block text-sm">Coleção de cenas exclusiva SeshReel</span>
    <span class="block text-[11px]" style="color: var(--sr-text-muted)">
      Isola suas cenas pessoais e evita o popup de compartilhamento de tela (PipeWire) no Linux Wayland.
    </span>
  </div>
  <ToggleSwitch
    checked={draft.obs.use_isolated_collection ?? true}
    label="Usar coleção exclusiva SeshReel"
    onChange={(v) => (draft.obs.use_isolated_collection = v)}
  />
</div>

{#if sysInfo?.obs_pipewire_hint}
  <div
    class="rounded-2xl px-4 py-3 text-xs leading-relaxed"
    style="background: var(--sr-warning-soft); border: 1px solid rgba(245, 158, 11, 0.35); color: var(--sr-text)"
  >
    <strong style="color: var(--sr-warning)">Aviso de compartilhamento de tela (PipeWire):</strong>
    {sysInfo.obs_pipewire_hint}
  </div>
{/if}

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

  {#if draft.obs.audio_mode !== 'desktop'}
    <div class="flex items-center justify-between gap-3 rounded-xl px-3.5 py-2.5" style="background: var(--sr-surface-high)">
      <div class="min-w-0">
        <span class="block text-xs font-medium">Permitir fallback para áudio do desktop</span>
        <span class="block text-[10px]" style="color: var(--sr-text-muted)">
          Desligado por padrão para sua privacidade (nunca grava Discord/navegador por engano). Se o isolamento falhar, o SeshReel avisa imediatamente.
        </span>
      </div>
      <ToggleSwitch
        checked={draft.obs.fallback_to_desktop_audio ?? false}
        label="Permitir fallback para áudio do desktop"
        onChange={(v) => (draft.obs.fallback_to_desktop_audio = v)}
      />
    </div>
  {/if}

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

<div
  class="rounded-2xl px-4 py-3 text-[11px] leading-relaxed"
  style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted)"
>
  <strong style="color: var(--sr-text)">Pasta de gravação:</strong> sincronizada automaticamente com
  <strong>Ajustes &gt; Destino</strong> antes de cada gravação. Para conferir manualmente no OBS:
  <em>Configurações → Saída → Gravação → Caminho de gravação</em>.
</div>

{#if sysInfo?.obs_encoder_hint}
  <div
    class="rounded-2xl px-4 py-3 text-xs leading-relaxed"
    style="background: var(--sr-warning-soft); border: 1px solid rgba(245, 158, 11, 0.35); color: var(--sr-text)"
  >
    <strong style="color: var(--sr-warning)">Dica de desempenho:</strong>
    {sysInfo.obs_encoder_hint}
  </div>
{/if}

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
    onclick={runTestRecording}
    disabled={testingRec}
    class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2 text-xs font-semibold"
    style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
  >
    {testingRec ? 'Gravando teste (5s)…' : 'Testar gravação (5s)'}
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

{#if recTestResult}
  <div
    class="rounded-2xl p-4 text-xs leading-relaxed"
    style={recTestResult.ok && recTestResult.warnings.length === 0
      ? 'background: var(--sr-success-soft); color: var(--sr-success)'
      : recTestResult.ok
        ? 'background: var(--sr-warning-soft); border: 1px solid rgba(245, 158, 11, 0.35); color: var(--sr-text)'
        : 'background: var(--sr-error-soft); color: var(--sr-error)'}
  >
    <p class="font-semibold">{recTestResult.summary}</p>
    {#if recTestResult.warnings.length > 0}
      <ul class="mt-1.5 list-disc space-y-0.5 pl-4 opacity-90">
        {#each recTestResult.warnings as w}
          <li>{w}</li>
        {/each}
      </ul>
    {/if}
  </div>
{/if}

{#if recTestError}
  <div class="rounded-2xl p-4 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
    {recTestError}
  </div>
{/if}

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
  <div
    class="rounded-2xl p-4 text-xs"
    style={obsErrorCode === 'obs_not_running'
      ? 'background: var(--sr-warning-soft); border: 1px solid rgba(245, 158, 11, 0.35); color: var(--sr-text)'
      : 'background: var(--sr-error-soft); color: var(--sr-error)'}
  >
    <p class="font-semibold" style={obsErrorCode === 'obs_not_running' ? 'color: var(--sr-warning)' : ''}>
      {obsError}
    </p>
    {#if obsAction}<p class="mt-1 opacity-90">{obsAction}</p>{/if}
  </div>
{/if}
