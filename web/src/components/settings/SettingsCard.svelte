<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    id?: string;
    title: string;
    description?: string;
    badge?: string;
    children: Snippet;
  }

  let { id, title, description, badge, children }: Props = $props();
</script>

<section
  {id}
  class="flex flex-col gap-4 rounded-2xl p-5 scroll-mt-6"
  style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)"
>
  <div class="flex flex-wrap items-start justify-between gap-2">
    <div class="min-w-0">
      <div class="flex flex-wrap items-center gap-2">
        <h3 class="sr-font-display text-sm font-semibold" style="color: var(--sr-text)">
          {title}
        </h3>
        {#if badge}
          <span
            class="sr-font-display rounded-full px-2 py-0.5 text-[10px] font-semibold"
            style="background: var(--sr-accent-soft); color: var(--sr-accent)"
          >
            {badge}
          </span>
        {/if}
      </div>
      {#if description}
        <p class="mt-0.5 text-xs leading-relaxed" style="color: var(--sr-text-muted)">
          {description}
        </p>
      {/if}
    </div>
  </div>

  {@render children()}
</section>
