<script lang="ts">
  import { Sparkles } from 'lucide-svelte';
  import type { AiQuotaSummary, AppConfig } from '../../lib/types';

  interface Props {
    aiQuota: AiQuotaSummary | null;
    config: AppConfig;
    onOpenSettings: (tab?: string) => void;
  }

  let { aiQuota, config, onOpenSettings }: Props = $props();

  const aiTokenPct = $derived(
    aiQuota && aiQuota.daily_token_limit > 0
      ? Math.min(100, Math.round((aiQuota.total_tokens_today / aiQuota.daily_token_limit) * 100))
      : 0
  );
  const aiReqPct = $derived(
    aiQuota && aiQuota.daily_request_limit > 0
      ? Math.min(100, Math.round((aiQuota.requests_today / aiQuota.daily_request_limit) * 100))
      : 0
  );
  const aiNearLimit = $derived(
    aiQuota != null && !aiQuota.quota_exhausted && (aiTokenPct >= 80 || aiReqPct >= 80)
  );
</script>

<div class="sr-glass flex flex-col gap-4 rounded-3xl p-6">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="flex items-center gap-2.5">
      <Sparkles size={18} style="color: var(--sr-accent)" />
      <div>
        <span class="sr-font-display block text-sm font-semibold">IA &amp; Tokens (API / CLI)</span>
        <span class="text-[11px]" style="color: var(--sr-text-muted)">
          {(aiQuota?.active_provider ?? config.ai.provider).toUpperCase()} · {aiQuota?.active_model ?? (config.ai.provider === 'api' ? config.ai.api_model : config.ai.cli_command)}
        </span>
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <span
        class="sr-font-display rounded-full px-3 py-1 text-xs font-semibold"
        style={aiQuota?.quota_exhausted
          ? 'background: var(--sr-error-soft); color: var(--sr-error);'
          : aiNearLimit
            ? 'background: var(--sr-warning-soft); color: var(--sr-warning);'
            : 'background: var(--sr-success-soft); color: var(--sr-success);'}
      >
        {aiQuota?.quota_exhausted
          ? 'Cota / Tokens esgotados hoje'
          : aiNearLimit
            ? 'Limite próximo'
            : 'Disponível'}
      </span>
      <button
        type="button"
        onclick={() => onOpenSettings('IA')}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1 text-[11px] font-semibold"
        style="background: var(--sr-surface-high); color: var(--sr-text)"
      >
        Ajustes IA
      </button>
    </div>
  </div>

  <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
    <div class="rounded-2xl p-3" style="background: var(--sr-surface-low)">
      <span class="block text-[10px]" style="color: var(--sr-text-muted)">
        Tokens hoje {aiQuota?.has_estimated_tokens ? '(~estimado)' : '(exato)'}
      </span>
      <span class="sr-font-mono text-xl font-semibold">
        {(aiQuota?.total_tokens_today ?? 0).toLocaleString('pt-BR')}
      </span>
      {#if aiQuota && aiQuota.daily_token_limit > 0}
        <span class="sr-font-mono text-[10px] opacity-60">
          / {aiQuota.daily_token_limit.toLocaleString('pt-BR')}
        </span>
      {/if}
    </div>
    <div class="rounded-2xl p-3" style="background: var(--sr-surface-low)">
      <span class="block text-[10px]" style="color: var(--sr-text-muted)">Entrada / Saída</span>
      <span class="sr-font-mono text-sm font-semibold">
        {(aiQuota?.input_tokens_today ?? 0).toLocaleString('pt-BR')} / {(aiQuota?.output_tokens_today ?? 0).toLocaleString('pt-BR')}
      </span>
    </div>
    <div class="rounded-2xl p-3" style="background: var(--sr-surface-low)">
      <span class="block text-[10px]" style="color: var(--sr-text-muted)">Chamadas hoje</span>
      <span class="sr-font-mono text-xl font-semibold">{aiQuota?.requests_today ?? 0}</span>
      {#if aiQuota && aiQuota.daily_request_limit > 0}
        <span class="sr-font-mono text-[10px] opacity-60">
          / {aiQuota.daily_request_limit}
        </span>
      {/if}
    </div>
    <div class="rounded-2xl p-3" style="background: var(--sr-surface-low)">
      <span class="block text-[10px]" style="color: var(--sr-text-muted)">Total histórico</span>
      <span class="sr-font-mono text-xl font-semibold">
        {(aiQuota?.total_tokens_all_time ?? 0).toLocaleString('pt-BR')}
      </span>
    </div>
  </div>

  {#if aiQuota && aiQuota.daily_token_limit > 0}
    <div class="h-2.5 overflow-hidden rounded-full" style="background: var(--sr-surface-high)">
      <div
        class="h-full rounded-full transition-all duration-300"
        style="width: {Math.max(2, aiTokenPct)}%; background: {aiQuota.quota_exhausted ? 'var(--sr-error)' : aiNearLimit ? 'var(--sr-warning)' : 'var(--sr-accent)'}"
      ></div>
    </div>
  {:else if aiQuota && aiQuota.daily_request_limit > 0}
    <div class="h-2.5 overflow-hidden rounded-full" style="background: var(--sr-surface-high)">
      <div
        class="h-full rounded-full transition-all duration-300"
        style="width: {Math.max(2, aiReqPct)}%; background: {aiQuota.quota_exhausted ? 'var(--sr-error)' : aiNearLimit ? 'var(--sr-warning)' : 'var(--sr-accent)'}"
      ></div>
    </div>
  {/if}

  {#if aiQuota?.last_quota_error}
    <div
      class="rounded-2xl px-3.5 py-2.5 text-xs"
      style="background: var(--sr-error-soft); border: 1px solid rgba(239, 68, 68, 0.35); color: var(--sr-error)"
    >
      <strong>Limite atingido hoje ({aiQuota.quota_errors_today}x):</strong>
      {aiQuota.last_quota_error}
    </div>
  {/if}

  {#if aiQuota && aiQuota.by_provider.length > 0}
    <div class="flex flex-col gap-1.5">
      <span class="text-[10px] font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
        Por provedor hoje
      </span>
      <div class="grid gap-2 sm:grid-cols-2">
        {#each aiQuota.by_provider as row}
          <div
            class="flex items-center justify-between gap-2 rounded-xl px-3.5 py-2 text-xs"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)"
          >
            <div class="min-w-0">
              <span class="sr-font-mono font-semibold uppercase">{row.provider}</span>
              <span class="ml-1.5 truncate text-[11px]" style="color: var(--sr-text-muted)">{row.model}</span>
            </div>
            <div class="sr-font-mono shrink-0 text-[11px]" style="color: var(--sr-text-muted)">
              {row.has_estimated ? '~' : ''}{row.total_tokens.toLocaleString('pt-BR')} tok · {row.requests_today}x
              {#if row.quota_errors_today > 0}
                <span style="color: var(--sr-error)"> · {row.quota_errors_today} err</span>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  <p class="text-[11px] leading-relaxed" style="color: var(--sr-text-muted)">
    No modo <strong>API</strong> (Gemini/OpenAI), os tokens exibidos são exatos e erros HTTP 429 marcam o limite como esgotado automaticamente.
    No modo <strong>CLI</strong>, como as CLIs nem sempre expõem o saldo real da assinatura, os tokens são estimados (~1 token a cada 4 caracteres) e limites são detectados pelas respostas de erro da CLI.
  </p>
</div>
