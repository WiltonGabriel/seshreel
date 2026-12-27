<script lang="ts">
  import { AlertTriangle, Check, RotateCcw } from 'lucide-svelte';

  interface Props {
    dirty: boolean;
    saving: boolean;
    notice: string | null;
    saveError: string | null;
    saveLabel: string;
    savingLabel: string;
    onSave: () => void;
    onDiscard: () => void;
  }

  let {
    dirty,
    saving,
    notice,
    saveError,
    saveLabel,
    savingLabel,
    onSave,
    onDiscard
  }: Props = $props();
</script>

{#if dirty || saving || notice || saveError}
  <div
    class="sr-glass sticky bottom-24 z-30 flex flex-wrap items-center justify-between gap-3 rounded-2xl px-5 py-3"
    style="border: 1px solid {saveError ? 'var(--sr-error)' : dirty ? 'var(--sr-accent)' : 'var(--sr-border)'}"
  >
    <div class="flex items-center gap-2 text-xs font-semibold">
      {#if saveError}
        <AlertTriangle size={14} style="color: var(--sr-error)" />
        <span style="color: var(--sr-error)">{saveError}</span>
      {:else if notice}
        <Check size={14} style="color: var(--sr-success)" />
        <span style="color: var(--sr-success)">{notice}</span>
      {:else if dirty}
        <span class="h-2 w-2 rounded-full" style="background: var(--sr-accent)"></span>
        <span style="color: var(--sr-text)">Alterações não salvas</span>
      {/if}
    </div>

    <div class="flex items-center gap-2">
      {#if dirty && !saving}
        <button
          type="button"
          onclick={onDiscard}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          <RotateCcw size={12} />
          <span>Descartar</span>
        </button>
      {/if}
      <button
        type="button"
        onclick={onSave}
        disabled={saving}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2 text-xs font-semibold text-white disabled:opacity-60"
        style="background: var(--sr-accent); box-shadow: 0 8px 20px -6px var(--sr-accent-glow);"
      >
        {saving ? savingLabel : saveLabel}
      </button>
    </div>
  </div>
{/if}
