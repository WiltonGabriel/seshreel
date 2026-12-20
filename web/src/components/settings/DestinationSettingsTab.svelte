<script lang="ts">
  import { FolderOpen } from 'lucide-svelte';
  import { api } from '../../lib/api';
  import type { TranslationDict } from '../../lib/i18n';
  import type { AppConfig } from '../../lib/types';
  import YoutubeAuthPanel from './YoutubeAuthPanel.svelte';

  interface Props {
    draft: AppConfig;
    t: TranslationDict;
  }

  let { draft = $bindable(), t }: Props = $props();

  async function pickDestinationFolder() {
    const picked = await api.pickDirectory();
    if (picked) {
      draft.destination.local_output_dir = picked;
    }
  }
</script>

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
  <div class="grid gap-4 sm:grid-cols-2">
    <div class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold">{t.settings.folder}</span>
      <div class="flex gap-2">
        <input
          bind:value={draft.destination.local_output_dir}
          placeholder="~/Videos/SeshReel"
          class="sr-font-mono min-w-0 flex-1 rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
        <button
          type="button"
          onclick={pickDestinationFolder}
          class="sr-spring sr-font-display flex shrink-0 cursor-pointer items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          <FolderOpen size={14} />
          <span>{t.common.choose}</span>
        </button>
      </div>
    </div>
    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold">{t.settings.nameTemplate}</span>
      <input
        bind:value={draft.destination.local_filename_template}
        class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
    </label>
  </div>
{:else}
  <YoutubeAuthPanel bind:draft />
{/if}
