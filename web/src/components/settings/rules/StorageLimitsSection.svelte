<script lang="ts">
  import type { AppConfig } from '../../../lib/types';

  interface Props {
    draft: AppConfig;
  }

  let { draft = $bindable() }: Props = $props();
</script>

<div class="flex flex-col gap-3 rounded-2xl p-5" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div>
      <span class="sr-font-display block text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text)">
        Limite máximo de armazenamento do SeshReel
      </span>
      <span class="text-[11px]" style="color: var(--sr-text-muted)">
        Controla quanto espaço as pastas do app podem ocupar (0 = ilimitado). Em 80% você recebe aviso.
      </span>
    </div>
    <div class="flex flex-wrap gap-1.5">
      {#each [0, 50, 100, 250] as preset}
        <button
          type="button"
          onclick={() => (draft.rules.max_app_storage_gb = preset)}
          class="sr-spring sr-font-mono cursor-pointer rounded-full px-3 py-1 text-[11px] font-semibold"
          style={draft.rules.max_app_storage_gb === preset
            ? 'background: var(--sr-accent); color: #fff;'
            : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
        >
          {preset === 0 ? 'Ilimitado' : `${preset} GB`}
        </button>
      {/each}
    </div>
  </div>

  <div class="grid gap-3 sm:grid-cols-3">
    <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold">Teto do app (GB)</span>
      <input
        type="number"
        min="0"
        bind:value={draft.rules.max_app_storage_gb}
        class="sr-font-mono rounded-xl px-3.5 py-2 text-sm outline-none"
        style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
    </label>

    <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold">Ao atingir o limite</span>
      <select
        bind:value={draft.rules.max_app_storage_action}
        class="rounded-xl px-3 py-2 text-sm outline-none"
        style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
      >
        <option value="warn">Só avisar (notificação + alerta)</option>
        <option value="pause">Pausar novas gravações</option>
        <option value="cleanup_uploaded">Apagar antigos já enviados ao YouTube</option>
      </select>
    </label>

    <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold">Retenção após upload (dias)</span>
      <input
        type="number"
        min="0"
        bind:value={draft.rules.retention_days_after_upload}
        class="sr-font-mono rounded-xl px-3.5 py-2 text-sm outline-none"
        style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
    </label>
  </div>
</div>
