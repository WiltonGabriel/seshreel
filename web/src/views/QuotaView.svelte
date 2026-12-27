<script lang="ts">
  import type { TranslationDict } from '../lib/i18n';
  import type { AppConfig, AppStorageStatus, DailyQuotaSummary, DiskStatus } from '../lib/types';
  import ActiveRulesSummary from '../components/quota/ActiveRulesSummary.svelte';
  import AiQuotaCard from '../components/quota/AiQuotaCard.svelte';
  import StorageQuotaCards from '../components/quota/StorageQuotaCards.svelte';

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

  <StorageQuotaCards {quota} {disk} {appStorage} {config} {t} {onRefresh} />
  <AiQuotaCard aiQuota={quota?.ai ?? null} {config} {onOpenSettings} />
  <ActiveRulesSummary {config} />
</section>
