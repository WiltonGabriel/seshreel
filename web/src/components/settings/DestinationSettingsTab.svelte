<script lang="ts">
  import { FolderOpen } from 'lucide-svelte';
  import { api } from '../../lib/api';
  import type { TranslationDict } from '../../lib/i18n';
  import type { AppConfig, FolderLayout } from '../../lib/types';
  import YoutubeAuthPanel from './YoutubeAuthPanel.svelte';

  interface Props {
    draft: AppConfig;
    t: TranslationDict;
  }

  let { draft = $bindable(), t }: Props = $props();

  const basePreview = $derived((draft.destination.local_output_dir || '').trim() || '~/Vídeos/SeshReel');
  const layout = $derived<FolderLayout>(draft.destination.folder_layout ?? 'app_root');
  const layoutPreview = $derived.by(() => {
    const cleanBase = basePreview.replace(/\/+$/, '');
    const month = new Date().toISOString().slice(0, 7);
    switch (layout) {
      case 'by_game':
        return `${cleanBase}/<Jogo>/`;
      case 'by_game_date':
        return `${cleanBase}/<Jogo>/${month}/`;
      case 'by_date':
        return `${cleanBase}/${month}/`;
      default:
        return `${cleanBase}/`;
    }
  });

  async function pickDestinationFolder() {
    const picked = await api.pickDirectory();
    if (picked) {
      draft.destination.local_output_dir = picked;
    }
  }
</script>

<!-- Recording folder & layout (shared by Local and YouTube because OBS records here) -->
<div class="flex flex-col gap-3 rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
  <div>
    <span class="sr-font-display block text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text)">
      Pasta de gravação e organização
    </span>
    <span class="text-[11px]" style="color: var(--sr-text-muted)">
      O SeshReel define esta pasta automaticamente no OBS antes de cada gravação (via WebSocket v5).
    </span>
  </div>

  <div class="grid gap-3 sm:grid-cols-2">
    <div class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold">{t.settings.folder} base</span>
      <div class="flex gap-2">
        <input
          bind:value={draft.destination.local_output_dir}
          placeholder="~/Vídeos/SeshReel"
          class="sr-font-mono min-w-0 flex-1 rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
        <button
          type="button"
          onclick={pickDestinationFolder}
          class="sr-spring sr-font-display flex shrink-0 cursor-pointer items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        >
          <FolderOpen size={14} />
          <span>{t.common.choose}</span>
        </button>
      </div>
    </div>

    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold">Organização das pastas</span>
      <select
        value={layout}
        onchange={(e) => (draft.destination.folder_layout = (e.currentTarget as HTMLSelectElement).value as FolderLayout)}
        class="rounded-xl px-3.5 py-2.5 text-sm outline-none"
        style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
      >
        <option value="app_root">Pasta do app (padrão) — Vídeos/SeshReel/</option>
        <option value="by_game">Por jogo / playlist — Vídeos/SeshReel/&lt;Jogo&gt;/</option>
        <option value="by_game_date">Por jogo e mês — Vídeos/SeshReel/&lt;Jogo&gt;/AAAA-MM/</option>
        <option value="by_date">Por mês — Vídeos/SeshReel/AAAA-MM/</option>
      </select>
    </label>
  </div>

  <div class="rounded-xl px-3 py-2 text-[11px]" style="background: var(--sr-surface-high); color: var(--sr-text-muted)">
    Exemplo: <code class="sr-font-mono" style="color: var(--sr-text)">{layoutPreview}</code>
  </div>
</div>

<div class="grid grid-cols-2 gap-3">
  <button
    type="button"
    onclick={() => (draft.destination.mode = 'local')}
    class="sr-spring sr-card cursor-pointer rounded-2xl p-4 text-left"
    style={draft.destination.mode === 'local' ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft);' : ''}
  >
    <span class="sr-font-display text-sm font-semibold">Local</span>
  </button>
  <button
    type="button"
    onclick={() => (draft.destination.mode = 'youtube')}
    class="sr-spring sr-card cursor-pointer rounded-2xl p-4 text-left"
    style={draft.destination.mode === 'youtube' ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft);' : ''}
  >
    <span class="sr-font-display text-sm font-semibold">YouTube</span>
  </button>
</div>

{#if draft.destination.mode === 'local'}
  <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
    <span class="sr-font-display font-semibold">{t.settings.nameTemplate}</span>
    <input
      bind:value={draft.destination.local_filename_template}
      class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
      style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
    />
  </label>
{:else}
  <YoutubeAuthPanel bind:draft />
{/if}
