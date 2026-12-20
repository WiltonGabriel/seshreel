<script lang="ts">
  interface Props {
    size?: number;
    spinning?: boolean;
    fast?: boolean;
  }
  let { size = 26, spinning = true, fast = false }: Props = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 32 32"
  fill="none"
  class={spinning ? (fast ? 'anim-spin-fast' : 'anim-spin-slow') : ''}
  aria-hidden="true"
>
  <circle cx="16" cy="16" r="14" stroke="currentColor" stroke-width="2.2" opacity="0.92" />
  <circle cx="16" cy="16" r="3.4" fill="currentColor" />
  <circle cx="16" cy="8.2" r="2.6" fill="currentColor" opacity="0.9" />
  <circle cx="22.8" cy="12.1" r="2.6" fill="currentColor" opacity="0.72" />
  <circle cx="22.8" cy="19.9" r="2.6" fill="currentColor" opacity="0.9" />
  <circle cx="16" cy="23.8" r="2.6" fill="currentColor" opacity="0.72" />
  <circle cx="9.2" cy="19.9" r="2.6" fill="currentColor" opacity="0.9" />
  <circle cx="9.2" cy="12.1" r="2.6" fill="currentColor" opacity="0.72" />
</svg>
