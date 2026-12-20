<script lang="ts">
  import { FolderOpen, UploadCloud } from 'lucide-svelte';
  import { api } from '../../lib/api';
  import type { AppConfig } from '../../lib/types';
  import YoutubeAuthPanel from '../settings/YoutubeAuthPanel.svelte';

  interface Props {
    draft: AppConfig;
  }

  let { draft = $bindable() }: Props = $props();

  async function pickOutput() {
    const dir = await api.pickDirectory();
    if (dir) draft.destination.local_output_dir = dir;
  }
</script>

<div class="flex flex-col gap-5">
  <div>
    <h2 class="sr-font-display text-xl font-bold">Destino dos vídeos</h2>
    <p class="mt-1 text-xs" style="color: var(--sr-text-muted)">
      Escolha se deseja publicar automaticamente no YouTube ou apenas salvar os arquivos organizados no computador.
    </p>
  </div>

  <div class="grid gap-3 sm:grid-cols-2">
    <button
      type="button"
      onclick={() => (draft.destination.mode = 'youtube')}
      class="sr-spring sr-card flex cursor-pointer flex-col items-start gap-2 rounded-2xl p-5 text-left"
      style={draft.destination.mode === 'youtube'
        ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft);'
        : ''}
    >
      <UploadCloud size={22} style="color: var(--sr-accent)" />
      <span class="sr-font-display text-base font-semibold">YouTube (automático)</span>
      <span class="text-[11px]" style="color: var(--sr-text-muted)">Upload resumível, capa, título e playlist</span>
    </button>

    <button
      type="button"
      onclick={() => (draft.destination.mode = 'local')}
      class="sr-spring sr-card flex cursor-pointer flex-col items-start gap-2 rounded-2xl p-5 text-left"
      style={draft.destination.mode === 'local'
        ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft);'
        : ''}
    >
      <FolderOpen size={22} style="color: var(--sr-success)" />
      <span class="sr-font-display text-base font-semibold">Pasta Local</span>
      <span class="text-[11px]" style="color: var(--sr-text-muted)">Salva .mp4, capa .png e metadados .json</span>
    </button>
  </div>

  {#if draft.destination.mode === 'youtube'}
    <YoutubeAuthPanel bind:draft compact={true} />
  {:else}
    <div class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold">Pasta onde os vídeos finalizados serão salvos</span>
      <div class="flex gap-2">
        <input
          bind:value={draft.destination.local_output_dir}
          placeholder="~/Videos/SeshReel"
          class="sr-font-mono min-w-0 flex-1 rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
        <button
          type="button"
          onclick={pickOutput}
          class="sr-spring flex shrink-0 cursor-pointer items-center gap-1.5 rounded-xl px-4 py-2 text-xs font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          <FolderOpen size={14} /> Escolher
        </button>
      </div>
    </div>
  {/if}
</div>
