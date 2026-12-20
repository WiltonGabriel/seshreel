<script lang="ts">
  interface Props {
    size?: number;
    spinning?: boolean;
    fast?: boolean;
  }
  let { size = 28, spinning = true, fast = false }: Props = $props();
  const gradId = $derived(`sr-reel-bg-${Math.round(size)}`);
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 108 108"
  fill="none"
  aria-hidden="true"
>
  <defs>
    <linearGradient id={gradId} x1="0" y1="0" x2="108" y2="108" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#6D5DFC" />
      <stop offset="1" stop-color="#2E258E" />
    </linearGradient>
  </defs>
  <rect
    x="4"
    y="4"
    width="100"
    height="100"
    rx="24"
    fill="url(#{gradId})"
    stroke="rgba(255,255,255,0.18)"
    stroke-width="1.2"
  />
  <g transform="translate(54 54) scale(1.22) translate(-54 -54)">
    <g
      class={spinning ? (fast ? 'anim-spin-fast' : 'anim-spin-slow') : ''}
      style="transform-origin: 54px 54px;"
    >
      <circle cx="54" cy="54" r="26" fill="none" stroke="#FFFFFF" stroke-width="5.5" />
      <circle cx="54" cy="38.5" r="3.1" fill="#FFFFFF" />
      <circle cx="54" cy="69.5" r="3.1" fill="#FFFFFF" />
      <circle cx="35.5" cy="54" r="3.1" fill="#FFFFFF" />
      <circle cx="72.5" cy="54" r="3.1" fill="#FFFFFF" />
    </g>
    <path
      d="M49,45 L64,54 L49,63 Z"
      fill="#FFFFFF"
      stroke="#FFFFFF"
      stroke-width="1.5"
      stroke-linejoin="round"
    />
  </g>
</svg>
