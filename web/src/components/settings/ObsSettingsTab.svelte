<script lang="ts">
  import { api, ApiError } from '../../lib/api';
  import type { ResolvedLang } from '../../lib/i18n';
  import type {
    AppConfig,
    ObsConnectionInfo,
    ObsSceneSetupResult,
    SystemDiagnosticsInfo,
    TestRecordingResult
  } from '../../lib/types';
  import ObsAudioSection from './obs/ObsAudioSection.svelte';
  import ObsCaptureSceneSection from './obs/ObsCaptureSceneSection.svelte';
  import ObsConnectionSection from './obs/ObsConnectionSection.svelte';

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

<ObsConnectionSection bind:draft bind:obsPassword bind:launchArgsText {secretsConfigured} />
<ObsCaptureSceneSection bind:draft {resolvedLang} {sysInfo} />
<ObsAudioSection bind:draft {resolvedLang} />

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
