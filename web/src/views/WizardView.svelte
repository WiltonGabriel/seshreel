<script lang="ts">
  import { Check } from 'lucide-svelte';
  import { api } from '../lib/api';
  import {
    cloneConfig,
    DEFAULT_CONFIG,
    defaultCreatorPromptFor,
    defaultSystemPromptFor
  } from '../lib/defaults';
  import type { AppConfig, AppMode } from '../lib/types';
  import ReelLogo from '../components/common/ReelLogo.svelte';
  import AiProviderPanel from '../components/settings/AiProviderPanel.svelte';
  import WizardStepMode from '../components/wizard/WizardStepMode.svelte';
  import WizardStepInput from '../components/wizard/WizardStepInput.svelte';
  import WizardStepDestination from '../components/wizard/WizardStepDestination.svelte';
  import WizardStepStudioRules from '../components/wizard/WizardStepStudioRules.svelte';
  import WizardStepReview from '../components/wizard/WizardStepReview.svelte';

  interface Props {
    config: AppConfig;
    secretsConfigured?: string[];
    onComplete: (nextConfig: AppConfig) => void;
    onSkip: () => void;
  }

  let { config, secretsConfigured = [], onComplete, onSkip }: Props = $props();

  const steps = ['Modo', 'Entrada', 'Destino', 'IA', 'Estúdio', 'Revisão'];
  let step = $state(0);
  let draft = $state<AppConfig>(cloneConfig(DEFAULT_CONFIG));
  let obsPassword = $state('');
  let aiApiKey = $state('');
  let saving = $state(false);
  let saveError = $state<string | null>(null);
  let initialized = $state(false);

  $effect(() => {
    if (!initialized) {
      draft = cloneConfig(config);
      initialized = true;
    }
  });

  function selectMode(mode: AppMode) {
    draft.mode = mode;
    const hasAiKey = secretsConfigured.includes('ai_api_key') || Boolean(aiApiKey.trim());
    if (mode === 'creator') {
      // Preserve existing AI provider/key or YouTube connection if already configured.
      if (!hasAiKey && !draft.ai.cli_command.trim()) {
        draft.ai.provider = 'api';
        draft.ai.api_provider_preset = 'gemini';
        draft.ai.api_base_url = 'https://generativelanguage.googleapis.com';
        draft.ai.api_model = 'gemini-2.5-flash';
      }
      draft.ai.analyze_audio = true;
      draft.ai.system_prompt = defaultCreatorPromptFor('pt-BR');
      draft.editing.preset = 'basic';
      draft.editing.short_max_duration_secs = 180;
      draft.editing.short_thumbnail_style = null;
      draft.thumbnail.style = 'editorial';
      if (draft.destination.mode !== 'youtube') {
        draft.destination.youtube_privacy = 'unlisted';
      }
    } else {
      draft.ai.analyze_audio = false;
      draft.ai.system_prompt = defaultSystemPromptFor('pt-BR');
    }
  }

  async function finish() {
    saving = true;
    saveError = null;
    try {
      draft.ui.wizard_completed = true;
      await api.saveSettings(draft, {
        obsPassword: obsPassword || undefined,
        aiApiKey: aiApiKey || undefined
      });
      onComplete(draft);
    } catch (e) {
      saveError = e instanceof Error ? e.message : 'Erro ao salvar configuração inicial.';
    } finally {
      saving = false;
    }
  }
</script>

<div class="mx-auto flex min-h-[86vh] max-w-4xl flex-col items-center justify-center px-6 py-10">
  <div class="mb-6 flex items-center gap-3" style="color: var(--sr-accent)">
    <ReelLogo size={32} spinning={true} fast={false} />
    <span class="sr-font-display text-2xl font-bold tracking-tight" style="color: var(--sr-text)">
      SeshReel
    </span>
  </div>

  <!-- 6-step pill stepper -->
  <div class="sr-glass mb-6 flex flex-wrap items-center justify-center gap-1 rounded-full p-1.5">
    {#each steps as label, idx}
      <button
        type="button"
        onclick={() => (step = idx)}
        class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-semibold"
        style={idx === step
          ? 'background: var(--sr-accent); color: #fff; box-shadow: 0 6px 18px -6px var(--sr-accent-glow);'
          : idx < step
            ? 'background: var(--sr-success-soft); color: var(--sr-success);'
            : 'color: var(--sr-text-muted);'}
      >
        {#if idx < step}
          <Check size={12} />
        {/if}
        <span>{idx + 1}. {label}</span>
      </button>
    {/each}
  </div>

  <div class="sr-glass anim-float-in w-full rounded-3xl p-8">
    {#if step === 0}
      <WizardStepMode mode={draft.mode} onSelect={selectMode} />
    {:else if step === 1}
      <WizardStepInput bind:draft bind:obsPassword {secretsConfigured} />
    {:else if step === 2}
      <WizardStepDestination bind:draft />
    {:else if step === 3}
      <div class="flex flex-col gap-4">
        <div>
          <h2 class="sr-font-display text-xl font-bold">Inteligência Artificial</h2>
          <p class="mt-1 text-xs" style="color: var(--sr-text-muted)">
            Escolha a API gratuita do Google Gemini (recomendado para vídeos falados) ou uma CLI local.
          </p>
        </div>
        <AiProviderPanel bind:draft bind:aiApiKey {secretsConfigured} compact={true} />
      </div>
    {:else if step === 4}
      <WizardStepStudioRules bind:draft />
    {:else}
      <WizardStepReview
        {draft}
        hasObsPassword={Boolean(obsPassword) || secretsConfigured.includes('obs_password')}
        hasAiKey={Boolean(aiApiKey) || secretsConfigured.includes('ai_api_key')}
        onJump={(i) => (step = i)}
      />
    {/if}

    {#if saveError}
      <div class="mt-4 rounded-xl px-4 py-2.5 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
        {saveError}
      </div>
    {/if}

    <div class="mt-8 flex items-center justify-between">
      <button
        type="button"
        onclick={step === 0 ? onSkip : () => (step -= 1)}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2.5 text-xs font-semibold"
        style="background: var(--sr-surface); color: var(--sr-text-muted)"
      >
        {step === 0 ? 'Pular setup' : 'Voltar'}
      </button>

      {#if step < steps.length - 1}
        <button
          type="button"
          onclick={() => (step += 1)}
          class="sr-spring sr-font-display cursor-pointer rounded-full px-6 py-2.5 text-xs font-semibold text-white"
          style="background: var(--sr-accent)"
        >
          Continuar
        </button>
      {:else}
        <button
          type="button"
          onclick={finish}
          disabled={saving}
          class="sr-spring sr-font-display cursor-pointer rounded-full px-7 py-2.5 text-xs font-semibold text-white"
          style="background: var(--sr-success)"
        >
          {saving ? 'Salvando…' : 'Pronto, começar'}
        </button>
      {/if}
    </div>
  </div>
</div>
