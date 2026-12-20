<script lang="ts">
  interface Props {
    checked: boolean;
    label?: string;
    onChange: (next: boolean) => void;
  }

  let { checked, label = 'Alternar', onChange }: Props = $props();
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  onclick={() => onChange(!checked)}
  class="sr-spring relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full p-0.5"
  style="background: {checked ? 'var(--sr-accent)' : 'var(--sr-surface-high)'}; border: 1px solid {checked
    ? 'var(--sr-accent)'
    : 'var(--sr-border-strong)'};"
>
  <span
    class="inline-block h-4.5 w-4.5 rounded-full bg-white shadow-sm transition-transform duration-200"
    style="transform: translateX({checked ? '20px' : '0px'}); transition-timing-function: cubic-bezier(0.34, 1.56, 0.64, 1);"
  ></span>
</button>
