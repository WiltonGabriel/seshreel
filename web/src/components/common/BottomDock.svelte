<script lang="ts">
  import {
    Activity,
    Clapperboard,
    Gauge,
    History,
    Layers,
    LayoutGrid,
    Settings
  } from 'lucide-svelte';
  import type { TranslationDict } from '../../lib/i18n';
  import type { AppMode, NavTab } from '../../lib/types';

  interface Props {
    active: NavTab;
    appMode?: AppMode;
    t: TranslationDict;
    errorCount?: number;
    isRecording?: boolean;
    isFinalizing?: boolean;
    onSelect: (tab: NavTab) => void;
  }

  let {
    active,
    appMode = 'obs',
    t,
    errorCount = 0,
    isRecording = false,
    isFinalizing = false,
    onSelect
  }: Props = $props();

  const items = $derived<{ id: NavTab; label: string; icon: typeof Layers }[]>([
    { id: 'fila', label: t.nav.fila, icon: Layers },
    {
      id: 'jogos',
      label: appMode === 'creator' ? 'Projetos' : t.nav.jogos,
      icon: appMode === 'creator' ? Clapperboard : LayoutGrid
    },
    { id: 'cota', label: t.nav.cota, icon: Gauge },
    { id: 'historico', label: t.nav.historico, icon: History },
    { id: 'logs', label: t.nav.logs, icon: Activity },
    { id: 'ajustes', label: t.nav.ajustes, icon: Settings }
  ]);
</script>

<nav
  class="fixed bottom-5 left-1/2 z-50 -translate-x-1/2"
  aria-label="Navegação principal"
>
  <div class="sr-glass flex items-center gap-1.5 rounded-full px-2.5 py-2">
    {#each items as item}
      <button
        type="button"
        onclick={() => onSelect(item.id)}
        class="sr-spring sr-font-display relative flex cursor-pointer items-center gap-2 rounded-full px-4 py-2 text-[13px] font-semibold hover:-translate-y-0.5"
        style={active === item.id
          ? 'background: var(--sr-accent); color: #fff; box-shadow: 0 8px 20px -6px var(--sr-accent-glow);'
          : 'color: var(--sr-text-muted);'}
      >
        <item.icon size={15} strokeWidth={active === item.id ? 2.3 : 2} />
        <span>{item.label}</span>

        {#if item.id === 'fila' && isRecording}
          <span
            class="anim-rec-pulse inline-flex h-2.5 w-2.5 shrink-0 rounded-full"
            style="background: var(--sr-coral)"
            aria-label="Gravando"
          ></span>
        {:else if item.id === 'fila' && isFinalizing}
          <span
            class="inline-flex h-2 w-2 shrink-0 rounded-full"
            style="background: {active === 'fila' ? '#fff' : 'var(--sr-accent)'}"
            aria-label="Finalizando"
          ></span>
        {/if}

        {#if item.id === 'logs' && errorCount > 0 && active !== item.id}
          <span
            class="flex h-4 min-w-4 items-center justify-center rounded-full px-1 text-[10px] font-bold"
            style="background: var(--sr-error); color: #0E0D16"
          >
            {errorCount > 9 ? '9+' : errorCount}
          </span>
        {/if}
      </button>
    {/each}
  </div>
</nav>
