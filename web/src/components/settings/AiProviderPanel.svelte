<script lang="ts">
  import { ExternalLink, Loader2 } from 'lucide-svelte';
  import { api, ApiError } from '../../lib/api';
  import type { AiTestResult, AppConfig } from '../../lib/types';
  import ToggleSwitch from '../common/ToggleSwitch.svelte';

  interface Props {
    draft: AppConfig;
    aiApiKey: string;
    secretsConfigured: string[];
    compact?: boolean;
  }

  let {
    draft = $bindable(),
    aiApiKey = $bindable(),
    secretsConfigured,
    compact = false
  }: Props = $props();

  let testing = $state(false);
  let elapsedSecs = $state(0);
  let testResult = $state<AiTestResult | null>(null);
  let testError = $state<string | null>(null);
  let testAction = $state<string | null>(null);
  let discovering = $state(false);
  let discoveredModels = $state<string[]>([]);
  let discoverMsg = $state<string | null>(null);

  async function discoverModels() {
    discovering = true;
    discoverMsg = null;
    try {
      const list = await api.listAiModels(draft.ai, aiApiKey || undefined);
      discoveredModels = list;
      discoverMsg = list.length > 0
        ? `${list.length} modelo(s) encontrado(s) — clique no campo Modelo para escolher.`
        : 'Nenhum modelo retornado pela API.';
    } catch (e) {
      discoverMsg = e instanceof ApiError && e.payload ? e.payload.root_cause : 'Falha ao consultar modelos.';
    } finally {
      discovering = false;
    }
  }

  function selectCliPreset(preset: 'agy' | 'claude' | 'codex' | 'custom') {
    draft.ai.cli_preset = preset;
    if (preset === 'agy') draft.ai.cli_command = 'agy -p';
    if (preset === 'claude') draft.ai.cli_command = 'claude -p';
    if (preset === 'codex') draft.ai.cli_command = 'codex exec';
  }

  function handleCliCommandInput(val: string) {
    draft.ai.cli_command = val;
    const trimmed = val.trim();
    if (trimmed === 'agy -p') {
      draft.ai.cli_preset = 'agy';
    } else if (trimmed === 'claude -p') {
      draft.ai.cli_preset = 'claude';
    } else if (trimmed === 'codex exec') {
      draft.ai.cli_preset = 'codex';
    } else {
      draft.ai.cli_preset = 'custom';
    }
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

  async function runTest() {
    testing = true;
    elapsedSecs = 0;
    testResult = null;
    testError = null;
    testAction = null;
    const timer = setInterval(() => {
      elapsedSecs += 1;
    }, 1000);
    try {
      testResult = await api.testAi(draft.ai, aiApiKey || undefined);
    } catch (e) {
      if (e instanceof ApiError && e.payload) {
        testError = e.payload.root_cause;
        testAction = e.payload.suggested_action;
      } else {
        testError = 'Falha ao testar IA.';
      }
    } finally {
      clearInterval(timer);
      testing = false;
    }
  }
</script>

<div class="flex flex-col gap-4">
  <div class="grid grid-cols-2 gap-3">
    <button
      type="button"
      onclick={() => (draft.ai.provider = 'api')}
      class="sr-spring sr-card cursor-pointer rounded-2xl p-4 text-left"
      style={draft.ai.provider === 'api' ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft);' : ''}
    >
      <span class="sr-font-display block text-sm font-semibold">API (Nuvem / Ollama)</span>
      <span class="text-[11px]" style="color: var(--sr-text-muted)">Gemini gratuito, OpenAI ou Ollama local</span>
    </button>
    <button
      type="button"
      onclick={() => (draft.ai.provider = 'cli')}
      class="sr-spring sr-card cursor-pointer rounded-2xl p-4 text-left"
      style={draft.ai.provider === 'cli' ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft);' : ''}
    >
      <span class="sr-font-display block text-sm font-semibold">CLI Local</span>
      <span class="text-[11px]" style="color: var(--sr-text-muted)">agy -p, claude -p ou codex exec</span>
    </button>
  </div>

  {#if draft.ai.provider === 'api'}
    <div class="flex flex-wrap gap-2">
      {#each ['gemini', 'openai', 'ollama'] as preset}
        <button
          type="button"
          onclick={() => selectApiPreset(preset)}
          class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-semibold capitalize"
          style={draft.ai.api_provider_preset === preset ? 'background: var(--sr-accent); color: #fff;' : 'background: var(--sr-surface-low); color: var(--sr-text-muted);'}
        >
          {preset === 'gemini' ? 'Gemini (grátis)' : preset}
        </button>
      {/each}
    </div>

    {#if draft.ai.api_provider_preset === 'gemini'}
      <div class="rounded-2xl p-3.5 text-xs leading-relaxed" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted)">
        <strong>Como pegar sua chave gratuita do Google Gemini:</strong>
        <ol class="mt-1.5 pl-4 list-decimal space-y-0.5">
          <li>
            Abra o <a href="https://aistudio.google.com/apikey" target="_blank" rel="noreferrer" class="underline inline-flex items-center gap-1" style="color: var(--sr-accent)">Google AI Studio <ExternalLink size={10} /></a> e entre com sua conta Google.
          </li>
          <li>Clique em <strong>Create API key</strong> e copie o código gerado.</li>
          <li>Cole no campo <strong>Chave API / Token</strong> abaixo e clique em <strong>Testar</strong>.</li>
        </ol>
      </div>
    {/if}

    <div class="grid gap-3 sm:grid-cols-2">
      <div class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
        <div class="flex items-center justify-between gap-2">
          <span class="sr-font-display font-semibold">Modelo</span>
          <button
            type="button"
            disabled={discovering}
            onclick={discoverModels}
            class="sr-spring cursor-pointer rounded-full px-2.5 py-0.5 text-[10px] font-semibold"
            style="background: var(--sr-surface-high); color: var(--sr-accent)"
          >
            {discovering ? 'Buscando…' : 'Descobrir modelos'}
          </button>
        </div>
        <input
          bind:value={draft.ai.api_model}
          list="sr-ai-models-list"
          placeholder="gemini-2.5-flash"
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
        <datalist id="sr-ai-models-list">
          {#each discoveredModels as m}
            <option value={m}></option>
          {/each}
        </datalist>
        {#if discoverMsg}
          <span class="text-[10px]" style="color: var(--sr-text-muted)">{discoverMsg}</span>
        {/if}
      </div>
      <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">URL base</span>
        <input
          bind:value={draft.ai.api_base_url}
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>
    </div>

    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <div class="flex items-center justify-between">
        <span class="sr-font-display font-semibold">Chave API / Token</span>
        {#if secretsConfigured.includes('ai_api_key')}
          <span class="text-[11px]" style="color: var(--sr-success)">Salva no cofre</span>
        {/if}
      </div>
      <input
        type="password"
        bind:value={aiApiKey}
        placeholder={secretsConfigured.includes('ai_api_key') ? '•••••••• (deixe vazio para manter)' : 'AIza... ou sk-...'}
        class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
    </label>
  {:else}
    <div class="flex flex-wrap gap-2">
      <button
        type="button"
        onclick={() => selectCliPreset('agy')}
        class="sr-spring sr-font-mono cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-medium"
        style={draft.ai.cli_preset === 'agy' ? 'background: var(--sr-accent); color: #fff;' : 'background: var(--sr-surface-low); color: var(--sr-text-muted);'}
      >
        agy -p
      </button>
      <button
        type="button"
        onclick={() => selectCliPreset('claude')}
        class="sr-spring sr-font-mono cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-medium"
        style={draft.ai.cli_preset === 'claude' ? 'background: var(--sr-accent); color: #fff;' : 'background: var(--sr-surface-low); color: var(--sr-text-muted);'}
      >
        claude -p
      </button>
      <button
        type="button"
        onclick={() => selectCliPreset('codex')}
        class="sr-spring sr-font-mono cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-medium"
        style={draft.ai.cli_preset === 'codex' ? 'background: var(--sr-accent); color: #fff;' : 'background: var(--sr-surface-low); color: var(--sr-text-muted);'}
      >
        codex exec
      </button>
      <button
        type="button"
        onclick={() => selectCliPreset('custom')}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-medium"
        style={draft.ai.cli_preset === 'custom' ? 'background: var(--sr-accent); color: #fff;' : 'background: var(--sr-surface-low); color: var(--sr-text-muted);'}
      >
        Customizado
      </button>
    </div>

    <div class="grid gap-3 sm:grid-cols-3">
      <label class="grid gap-1.5 text-xs sm:col-span-2" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Comando (editar muda para Customizado automaticamente)</span>
        <input
          value={draft.ai.cli_command}
          oninput={(e) => handleCliCommandInput((e.currentTarget as HTMLInputElement).value)}
          placeholder="agy -p, claude -p ou codex exec"
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>
      <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Timeout (s)</span>
        <input
          type="number"
          min="10"
          bind:value={draft.ai.cli_timeout_secs}
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>
    </div>
  {/if}

  <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
    <div>
      <span class="text-sm font-medium block">Analisar áudio do vídeo (Gemini)</span>
      <span class="text-[11px]" style="color: var(--sr-text-muted)">
        Recomendado para vídeos falados: a IA escuta o conteúdo para gerar título, capítulos e capa exatos.
      </span>
    </div>
    <ToggleSwitch
      checked={draft.ai.analyze_audio}
      label="Analisar áudio do vídeo"
      onChange={(v) => (draft.ai.analyze_audio = v)}
    />
  </div>

  {#if !compact}
    <div class="grid gap-3 sm:grid-cols-2">
      <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Frames extraídos</span>
        <input
          type="number"
          min="4"
          max="30"
          bind:value={draft.ai.frame_count}
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>
      <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Episódios na memória</span>
        <input
          type="number"
          min="0"
          max="20"
          bind:value={draft.ai.memory_episodes_count}
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>
      <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Limite diário de tokens (0 = só monitorar)</span>
        <input
          type="number"
          min="0"
          bind:value={draft.ai.daily_token_limit}
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>
      <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Limite diário de chamadas (0 = só monitorar)</span>
        <input
          type="number"
          min="0"
          bind:value={draft.ai.daily_request_limit}
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>
    </div>
  {/if}

  <div class="flex flex-wrap items-center gap-3">
    <button
      type="button"
      onclick={runTest}
      disabled={testing}
      class="sr-spring sr-font-display flex cursor-pointer items-center gap-2 rounded-full px-5 py-2 text-xs font-semibold"
      style="background: var(--sr-surface-high); color: var(--sr-text)"
    >
      {#if testing}
        <Loader2 size={13} class="animate-spin" />
        <span>Testando… ({elapsedSecs}s)</span>
      {:else}
        <span>Testar conexão IA</span>
      {/if}
    </button>
    {#if testing}
      <span class="text-[11px]" style="color: var(--sr-text-muted)">
        CLIs locais costumam levar 5–15s na primeira resposta.
      </span>
    {/if}
    {#if testResult}
      <span class="text-xs font-semibold" style="color: var(--sr-success)">
        {testResult.provider} ({testResult.model}) OK · {testResult.latency_ms} ms
      </span>
    {/if}
  </div>

  {#if testError}
    <div class="rounded-2xl p-3.5 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
      <p class="font-semibold">{testError}</p>
      {#if testAction}<p class="mt-1 opacity-90">{testAction}</p>{/if}
    </div>
  {/if}
</div>
