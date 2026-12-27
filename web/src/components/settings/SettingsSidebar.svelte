<script lang="ts">
  import {
    Bell,
    Cpu,
    FolderOutput,
    Search,
    SlidersHorizontal,
    Sparkles,
    Timer,
    Video,
    Wand2,
    X
  } from 'lucide-svelte';
  import type { ResolvedLang } from '../../lib/i18n';
  import {
    filterSettingsSearch,
    SETTINGS_GROUPS,
    type SettingsSearchItem,
    type SettingsTabId,
    type SettingsTabMeta
  } from '../../lib/settingsIndex';
  import type { AppMode } from '../../lib/types';

  interface TabDef {
    id: SettingsTabId;
    label: string;
    meta: SettingsTabMeta;
  }

  interface Props {
    tabs: TabDef[];
    activeTab: SettingsTabId;
    mode: AppMode;
    resolvedLang: ResolvedLang;
    onSelectTab: (tabId: SettingsTabId, sectionId?: string) => void;
  }

  let { tabs, activeTab, mode, resolvedLang, onSelectTab }: Props = $props();

  let searchQuery = $state('');
  const searchResults = $derived<SettingsSearchItem[]>(filterSettingsSearch(searchQuery, mode));

  const iconMap: Record<SettingsTabId, typeof SlidersHorizontal> = {
    Geral: SlidersHorizontal,
    OBS: Video,
    Gravação: Timer,
    Estúdio: Wand2,
    IA: Sparkles,
    Destino: FolderOutput,
    Alertas: Bell,
    Sistema: Cpu
  };

  const enrichedTabs = $derived(tabs.map((tab) => ({ ...tab, icon: iconMap[tab.id] })));

  const groupedTabs = $derived(
    SETTINGS_GROUPS.map((group) => ({
      ...group,
      items: enrichedTabs.filter((tab) => tab.meta.group === group.id)
    })).filter((group) => group.items.length > 0)
  );

  function pickSearchResult(item: SettingsSearchItem) {
    onSelectTab(item.tabId, item.sectionId);
    searchQuery = '';
  }
</script>

<aside class="flex flex-col gap-4 lg:sticky lg:top-6 lg:self-start">
  <!-- Instant search -->
  <div class="relative">
    <div
      class="flex items-center gap-2 rounded-2xl px-3.5 py-2.5"
      style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)"
    >
      <Search size={14} class="shrink-0" style="color: var(--sr-text-muted)" />
      <input
        bind:value={searchQuery}
        placeholder={resolvedLang === 'en' ? 'Search settings…' : 'Buscar ajuste…'}
        aria-label={resolvedLang === 'en' ? 'Search settings' : 'Buscar ajuste'}
        class="min-w-0 flex-1 bg-transparent text-xs outline-none"
        style="color: var(--sr-text)"
      />
      {#if searchQuery}
        <button
          type="button"
          onclick={() => (searchQuery = '')}
          aria-label="Limpar busca"
          class="cursor-pointer opacity-70 hover:opacity-100"
        >
          <X size={13} />
        </button>
      {/if}
    </div>

    {#if searchQuery.trim()}
      <div
        class="sr-glass absolute inset-x-0 top-full z-20 mt-1.5 flex flex-col gap-1 rounded-2xl p-2"
        style="border: 1px solid var(--sr-border-strong)"
      >
        {#if searchResults.length === 0}
          <span class="px-3 py-2 text-xs" style="color: var(--sr-text-muted)">
            {resolvedLang === 'en' ? 'No matching setting.' : 'Nenhum ajuste encontrado.'}
          </span>
        {:else}
          {#each searchResults as item (`${item.tabId}-${item.sectionId ?? item.title}`)}
            <button
              type="button"
              onclick={() => pickSearchResult(item)}
              class="flex cursor-pointer flex-col items-start rounded-xl px-3 py-2 text-left transition-colors hover:opacity-90"
              style="background: var(--sr-surface-low)"
            >
              <span class="sr-font-display text-xs font-semibold" style="color: var(--sr-text)">
                {item.title}
                <span class="ml-1 font-normal" style="color: var(--sr-accent)">· {item.tabId}</span>
              </span>
              <span class="text-[11px]" style="color: var(--sr-text-muted)">{item.description}</span>
            </button>
          {/each}
        {/if}
      </div>
    {/if}
  </div>

  <!-- Mobile compact pills -->
  <div class="flex flex-wrap gap-1.5 lg:hidden">
    {#each enrichedTabs as tab (tab.id)}
      <button
        type="button"
        onclick={() => onSelectTab(tab.id)}
        class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-semibold"
        style={activeTab === tab.id
          ? 'background: var(--sr-accent); color: #fff;'
          : 'background: var(--sr-surface-low); color: var(--sr-text-muted); border: 1px solid var(--sr-border);'}
      >
        <tab.icon size={13} />
        <span>{tab.label}</span>
      </button>
    {/each}
  </div>

  <!-- Desktop grouped sidebar -->
  <nav class="hidden flex-col gap-4 lg:flex" aria-label="Categorias de ajustes">
    {#each groupedTabs as group (group.id)}
      <div class="flex flex-col gap-1">
        <span
          class="sr-font-display px-3 pb-1 text-[10px] font-semibold uppercase tracking-wider"
          style="color: var(--sr-text-muted)"
        >
          {resolvedLang === 'en' ? group.labelEn : group.labelPt}
        </span>
        {#each group.items as tab (tab.id)}
          <button
            type="button"
            onclick={() => onSelectTab(tab.id)}
            class="sr-spring flex cursor-pointer items-start gap-3 rounded-2xl px-3 py-2.5 text-left"
            style={activeTab === tab.id
              ? 'background: var(--sr-accent-soft); border: 1px solid rgba(109, 93, 252, 0.35); color: var(--sr-text);'
              : 'background: transparent; border: 1px solid transparent; color: var(--sr-text-muted);'}
          >
            <div
              class="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-xl"
              style={activeTab === tab.id
                ? 'background: var(--sr-accent); color: #fff;'
                : 'background: var(--sr-surface-low); color: var(--sr-text-muted);'}
            >
              <tab.icon size={14} />
            </div>
            <div class="min-w-0">
              <span class="sr-font-display block text-xs font-semibold" style={activeTab === tab.id ? 'color: var(--sr-text)' : ''}>
                {tab.label}
              </span>
              <span class="block truncate text-[10px]" style="color: var(--sr-text-muted)">
                {resolvedLang === 'en' ? tab.meta.subtitleEn : tab.meta.subtitlePt}
              </span>
            </div>
          </button>
        {/each}
      </div>
    {/each}
  </nav>
</aside>
