<script lang="ts">
  import { Film, FolderCheck, HardDrive, Layers, Scissors, ShieldCheck, Smartphone, Sparkles, Trash2, UploadCloud } from 'lucide-svelte';
  import { api, formatGb } from '../lib/api';
  import type { TranslationDict } from '../lib/i18n';
  import type { AppConfig, AppStorageStatus, DailyQuotaSummary, DiskStatus } from '../lib/types';
  import ConfirmButton from '../components/common/ConfirmButton.svelte';

  interface Props {
    quota: DailyQuotaSummary | null;
    disk: DiskStatus | null;
    appStorage?: AppStorageStatus | null;
    config: AppConfig;
    t: TranslationDict;
    onOpenSettings: (tab?: string) => void;
    onRefresh?: () => void;
  }

  let { quota, disk, appStorage = null, config, t, onOpenSettings, onRefresh }: Props = $props();

  let cleaning = $state(false);
  let cleanupMsg = $state<string | null>(null);

  const apiPct = $derived(
    quota && quota.daily_limit > 0
      ? Math.min(100, Math.round((quota.units_used / quota.daily_limit) * 100))
      : 0
  );

  const estimatedUploads = $derived(
    quota ? Math.floor(quota.remaining_units / 1600) : Math.floor(config.destination.youtube_daily_quota_limit / 1600)
  );

  const totalGb = $derived(disk ? disk.total_bytes / (1024 * 1024 * 1024) : 0);
  const usedGb = $derived(disk ? Math.max(0, totalGb - disk.free_gb) : 0);
  const usedPct = $derived(totalGb > 0 ? Math.min(100, Math.round((usedGb / totalGb) * 100)) : 0);
  const guardPct = $derived(totalGb > 0 ? Math.min(100, Math.round((config.rules.disk_guard_min_gb / totalGb) * 100)) : 0);
  const usableGb = $derived(disk ? Math.max(0, disk.free_gb - config.rules.disk_guard_min_gb) : 0);
  const estHours1440p = $derived(Math.floor(usableGb / 2.8));

  const aiQuota = $derived(quota?.ai ?? null);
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

  const appPct = $derived(appStorage && appStorage.max_gb > 0 ? Math.min(100, Math.round(appStorage.usage_pct)) : 0);

  async function handleCleanup() {
    cleaning = true;
    cleanupMsg = null;
    try {
      const res = await api.cleanupUploadedFiles();
      cleanupMsg = res.removed_count > 0
        ? `${res.removed_count} arquivo(s) removido(s) (${formatGb(res.freed_gb)} liberados).`
        : 'Nenhum arquivo enviado pendente de limpeza.';
      onRefresh?.();
    } catch {
      cleanupMsg = 'Falha ao limpar arquivos.';
    } finally {
      cleaning = false;
    }
  }
</script>

<section class="anim-float-in flex flex-col gap-6">
  <div class="flex items-center justify-between">
    <h1 class="sr-font-display text-3xl font-bold tracking-tight">{t.quota.title}</h1>
    <button
      type="button"
      onclick={() => onOpenSettings('Gravação')}
      class="sr-spring sr-font-display cursor-pointer rounded-full px-4 py-2 text-xs font-semibold"
      style="background: var(--sr-surface-high); color: var(--sr-text)"
    >
      {t.quota.adjustLimits}
    </button>
  </div>

  <div class="grid gap-5 lg:grid-cols-3">
    <!-- YouTube API Quota -->
    <div class="sr-glass flex flex-col justify-between rounded-3xl p-6">
      <div>
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-2">
            <UploadCloud size={17} style="color: var(--sr-accent)" />
            <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
              YouTube API
            </span>
          </div>
          <span
            class="sr-font-mono rounded-full px-2.5 py-0.5 text-xs font-semibold"
            style="background: var(--sr-accent-soft); color: var(--sr-accent)"
          >
            {apiPct}%
          </span>
        </div>

        <div class="sr-font-mono mt-3 text-2xl font-semibold">
          {quota ? quota.units_used.toLocaleString('pt-BR') : '0'}
          <span class="text-sm opacity-50">
            / {(quota?.daily_limit ?? config.destination.youtube_daily_quota_limit).toLocaleString('pt-BR')}
          </span>
        </div>

        <div class="mt-3 h-2.5 overflow-hidden rounded-full" style="background: var(--sr-surface-high)">
          <div class="sr-shimmer-ribbon h-full rounded-full" style="width: {Math.max(2, apiPct)}%"></div>
        </div>
      </div>

      <div class="mt-5 grid grid-cols-3 gap-2">
        <div class="rounded-2xl p-2.5" style="background: var(--sr-surface-low)">
          <span class="block text-[10px]" style="color: var(--sr-text-muted)">Hoje</span>
          <span class="sr-font-mono text-lg font-semibold">{quota?.uploads_today ?? 0}</span>
        </div>
        <div class="rounded-2xl p-2.5" style="background: var(--sr-surface-low)">
          <span class="block text-[10px]" style="color: var(--sr-text-muted)">Cabem</span>
          <span class="sr-font-mono text-lg font-semibold">~{estimatedUploads}</span>
        </div>
        <div class="rounded-2xl p-2.5" style="background: var(--sr-surface-low)">
          <span class="block text-[10px]" style="color: var(--sr-text-muted)">Reset</span>
          <span class="sr-font-mono text-xs font-semibold">00:00 PT</span>
        </div>
      </div>
    </div>

    <!-- Disk Guard -->
    <div class="sr-glass flex flex-col justify-between rounded-3xl p-6">
      <div>
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-2">
            <HardDrive size={17} style="color: {disk?.is_low ? 'var(--sr-error)' : 'var(--sr-success)'}" />
            <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
              Disco do Sistema
            </span>
          </div>
          <span
            class="sr-font-display rounded-full px-2.5 py-0.5 text-xs font-semibold"
            style={disk?.is_low
              ? 'background: var(--sr-error-soft); color: var(--sr-error);'
              : 'background: var(--sr-success-soft); color: var(--sr-success);'}
          >
            {disk?.is_low ? t.quota.critical : t.quota.safe}
          </span>
        </div>

        <div class="sr-font-mono mt-3 text-2xl font-semibold">
          {disk ? formatGb(disk.free_gb) : '--'}
          <span class="text-sm opacity-50">{t.quota.free}</span>
        </div>

        <div class="relative mt-3 h-2.5 overflow-hidden rounded-full" style="background: var(--sr-surface-high)">
          <div
            class="h-full rounded-full transition-all duration-300"
            style="width: {usedPct}%; background: {disk?.is_low ? 'var(--sr-error)' : 'var(--sr-success)'}"
          ></div>
          {#if guardPct > 0}
            <div
              class="absolute top-0 bottom-0 w-0.5"
              style="right: {guardPct}%; background: var(--sr-warning);"
              title="Mínimo livre"
            ></div>
          {/if}
        </div>
      </div>

      <div class="mt-5 grid grid-cols-3 gap-2">
        <div class="rounded-2xl p-2.5" style="background: var(--sr-surface-low)">
          <span class="block text-[10px]" style="color: var(--sr-text-muted)">Mínimo livre</span>
          <span class="sr-font-mono text-base font-semibold">{config.rules.disk_guard_min_gb} GB</span>
        </div>
        <div class="rounded-2xl p-2.5" style="background: var(--sr-surface-low)">
          <span class="block text-[10px]" style="color: var(--sr-text-muted)">Autonomia</span>
          <span class="sr-font-mono text-base font-semibold" title="Estimativa aproximada em 1440p60 (~2,8 GB/h)">
            {disk ? `~${estHours1440p}h` : '--'}
          </span>
        </div>
        <div class="rounded-2xl p-2.5" style="background: var(--sr-surface-low)">
          <span class="block text-[10px]" style="color: var(--sr-text-muted)">Total</span>
          <span class="sr-font-mono text-base font-semibold">{totalGb > 0 ? formatGb(totalGb) : '--'}</span>
        </div>
      </div>
    </div>

    <!-- App Storage Quota -->
    <div class="sr-glass flex flex-col justify-between rounded-3xl p-6">
      <div>
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-2">
            <FolderCheck size={17} style="color: {appStorage?.exceeded ? 'var(--sr-error)' : appStorage?.warning ? 'var(--sr-warning)' : 'var(--sr-accent)'}" />
            <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
              Uso do SeshReel
            </span>
          </div>
          <span
            class="sr-font-display rounded-full px-2.5 py-0.5 text-xs font-semibold"
            style={appStorage?.exceeded
              ? 'background: var(--sr-error-soft); color: var(--sr-error);'
              : appStorage?.warning
                ? 'background: var(--sr-warning-soft); color: var(--sr-warning);'
                : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
          >
            {config.rules.max_app_storage_gb > 0 ? `${appPct}%` : 'Sem teto'}
          </span>
        </div>

        <div class="sr-font-mono mt-3 text-2xl font-semibold">
          {appStorage ? formatGb(appStorage.used_gb) : '--'}
          <span class="text-sm opacity-50">
            / {config.rules.max_app_storage_gb > 0 ? `${config.rules.max_app_storage_gb} GB` : '∞'}
          </span>
        </div>

        {#if config.rules.max_app_storage_gb > 0}
          <div class="mt-3 h-2.5 overflow-hidden rounded-full" style="background: var(--sr-surface-high)">
            <div
              class="h-full rounded-full transition-all duration-300"
              style="width: {Math.max(2, appPct)}%; background: {appStorage?.exceeded ? 'var(--sr-error)' : appStorage?.warning ? 'var(--sr-warning)' : 'var(--sr-accent)'}"
            ></div>
          </div>
        {/if}
      </div>

      <div class="mt-5 flex flex-col gap-2">
        <ConfirmButton
          label={cleaning ? 'Limpando…' : 'Limpar arquivos já enviados'}
          confirmLabel="Apagar arquivos?"
          disabled={cleaning}
          onConfirm={handleCleanup}
          class="sr-spring sr-font-display w-full cursor-pointer justify-center rounded-full px-4 py-2 text-xs font-semibold"
        />
        {#if cleanupMsg}
          <span class="text-[11px] text-center" style="color: var(--sr-text-muted)">{cleanupMsg}</span>
        {/if}
      </div>
    </div>
  </div>

  <!-- AI Tokens & Provider Quota -->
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

  <!-- Clear Rules Grid -->
  <div class="flex flex-col gap-3">
    <h2 class="sr-font-display px-1 text-sm font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
      Regras ativas
    </h2>

    <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
      <div class="sr-card flex items-start gap-3.5 rounded-2xl p-5">
        <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl" style="background: var(--sr-accent-soft); color: var(--sr-accent)">
          <Scissors size={18} />
        </div>
        <div>
          <span class="block text-xs font-semibold" style="color: var(--sr-text)">Corte automático</span>
          <span class="sr-font-mono text-lg font-semibold">
            {config.rules.split_interval_mins > 0 ? `${config.rules.split_interval_mins} min` : 'Desativado'}
          </span>
          <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
            Divide gravações longas em episódios separados.
          </span>
        </div>
      </div>

      <div class="sr-card flex items-start gap-3.5 rounded-2xl p-5">
        <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl" style="background: var(--sr-info-soft); color: var(--sr-info)">
          <Layers size={18} />
        </div>
        <div>
          <span class="block text-xs font-semibold" style="color: var(--sr-text)">Junção de final curto</span>
          <span class="sr-font-mono text-lg font-semibold">&lt; {config.rules.short_tail_merge_mins} min</span>
          <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
            Une sobras curtas ao episódio anterior sem re-encodar.
          </span>
        </div>
      </div>

      <div class="sr-card flex items-start gap-3.5 rounded-2xl p-5">
        <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl" style="background: var(--sr-warning-soft); color: var(--sr-warning)">
          <Trash2 size={18} />
        </div>
        <div>
          <span class="block text-xs font-semibold" style="color: var(--sr-text)">Descarte mínimo</span>
          <span class="sr-font-mono text-lg font-semibold">&lt; {config.rules.min_session_discard_secs} s</span>
          <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
            Gravações mais curtas que isso são apagadas sem salvar.
          </span>
        </div>
      </div>

      <div class="sr-card flex items-start gap-3.5 rounded-2xl p-5">
        <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl" style="background: var(--sr-accent-soft); color: var(--sr-accent)">
          <Smartphone size={18} />
        </div>
        <div>
          <span class="block text-xs font-semibold" style="color: var(--sr-text)">Curto (Shorts / TikTok)</span>
          <span class="sr-font-mono text-lg font-semibold">≤ {config.editing?.short_max_duration_secs ?? 180} s</span>
          <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
            Vídeos até esse tempo recebem preset e tag #Shorts.
          </span>
        </div>
      </div>

      <div class="sr-card flex items-start gap-3.5 rounded-2xl p-5">
        <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl" style="background: var(--sr-info-soft); color: var(--sr-info)">
          <Sparkles size={18} />
        </div>
        <div>
          <span class="block text-xs font-semibold" style="color: var(--sr-text)">Frames / Áudio IA</span>
          <span class="sr-font-mono text-lg font-semibold">
            {config.ai.frame_count}{config.ai.analyze_audio ? ' + áudio' : ''}
          </span>
          <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
            Imagens enviadas à IA para gerar título e capa.
          </span>
        </div>
      </div>

      <div class="sr-card flex items-start gap-3.5 rounded-2xl p-5">
        <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl" style="background: var(--sr-success-soft); color: var(--sr-success)">
          <ShieldCheck size={18} />
        </div>
        <div>
          <span class="block text-xs font-semibold" style="color: var(--sr-text)">Limpeza pós-upload</span>
          <span class="sr-font-display text-lg font-semibold">
            {config.rules.delete_local_after_upload
              ? 'Imediata'
              : config.rules.retention_days_after_upload > 0
                ? `${config.rules.retention_days_after_upload} dias`
                : 'Manual'}
          </span>
          <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
            Controla quando o .mp4 local é removido após YouTube.
          </span>
        </div>
      </div>
    </div>
  </div>
</section>
