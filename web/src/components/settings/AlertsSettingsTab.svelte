<script lang="ts">
  import { api } from '../../lib/api';
  import type { AppConfig } from '../../lib/types';
  import ToggleSwitch from '../common/ToggleSwitch.svelte';

  interface Props {
    draft: AppConfig;
    webhookUrl: string;
    secretsConfigured: string[];
  }

  let { draft = $bindable(), webhookUrl = $bindable(), secretsConfigured }: Props = $props();

  let testingNotif = $state(false);
  let notifNotice = $state<string | null>(null);
  let notifError = $state<string | null>(null);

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
</script>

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
