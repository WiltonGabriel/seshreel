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
