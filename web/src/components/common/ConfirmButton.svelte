<script lang="ts">
  import { X } from 'lucide-svelte';
  import type { Snippet } from 'svelte';

  interface Props {
    label: string;
    confirmLabel?: string;
    danger?: boolean;
    disabled?: boolean;
    timeoutMs?: number;
    class?: string;
    style?: string;
    icon?: Snippet;
    onConfirm: () => void | Promise<void>;
  }

  let {
    label,
    confirmLabel = 'Tem certeza?',
    danger = true,
    disabled = false,
    timeoutMs = 4000,
    class: className = 'sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-2 text-xs font-semibold',
    style: customStyle = 'background: var(--sr-surface-high); color: var(--sr-text)',
    icon,
    onConfirm
  }: Props = $props();

  let confirming = $state(false);
  let timer: ReturnType<typeof setTimeout> | null = null;

  function clearTimer() {
    if (timer) {
      clearTimeout(timer);
      timer = null;
    }
  }

  function cancel(e?: MouseEvent) {
    e?.stopPropagation();
    clearTimer();
    confirming = false;
  }

  function handleClick() {
    if (disabled) return;
    if (!confirming) {
      confirming = true;
      clearTimer();
      timer = setTimeout(() => {
        confirming = false;
        timer = null;
      }, timeoutMs);
      return;
    }
    clearTimer();
    confirming = false;
    void onConfirm();
  }

  const confirmStyle = $derived(
    danger
      ? 'background: var(--sr-error-soft); border: 1px solid var(--sr-error); color: var(--sr-error);'
      : 'background: var(--sr-warning-soft); border: 1px solid var(--sr-warning); color: var(--sr-warning);'
  );
</script>

{#if confirming}
  <span class="inline-flex items-center gap-1">
    <button
      type="button"
      onclick={handleClick}
      {disabled}
      class={className}
      style={confirmStyle}
    >
      <span>{confirmLabel}</span>
    </button>
    <button
      type="button"
      onclick={cancel}
      aria-label="Cancelar confirmação"
      class="sr-spring flex h-7 w-7 cursor-pointer items-center justify-center rounded-full"
      style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
    >
      <X size={12} />
    </button>
  </span>
{:else}
  <button
    type="button"
    onclick={handleClick}
    {disabled}
    class={className}
    style={customStyle}
  >
    {#if icon}
      {@render icon()}
    {/if}
    <span>{label}</span>
  </button>
{/if}
