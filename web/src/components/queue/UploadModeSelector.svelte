<script lang="ts">
  import { FolderDown, Rocket, Wand2 } from 'lucide-svelte';
  import type { UploadProcessingMode } from '../../lib/types';

  interface Props {
    uploadMode: UploadProcessingMode;
  }

  let { uploadMode = $bindable() }: Props = $props();
</script>

<div class="grid gap-2 sm:grid-cols-3">
  <button
    type="button"
    onclick={() => (uploadMode = 'raw')}
    class="sr-spring flex cursor-pointer items-center gap-2.5 rounded-2xl px-3.5 py-2.5 text-left"
    style={uploadMode === 'raw'
      ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent); color: var(--sr-text);'
      : 'background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted);'}
  >
    <Wand2 size={16} class="shrink-0" style={uploadMode === 'raw' ? 'color: var(--sr-accent)' : ''} />
    <div class="min-w-0">
      <div class="sr-font-display text-xs font-semibold">Bruto → Editar e publicar</div>
      <div class="text-[10px] opacity-80">Edita, gera título/capa e envia</div>
    </div>
  </button>

  <button
    type="button"
    onclick={() => (uploadMode = 'ready')}
    class="sr-spring flex cursor-pointer items-center gap-2.5 rounded-2xl px-3.5 py-2.5 text-left"
    style={uploadMode === 'ready'
      ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent); color: var(--sr-text);'
      : 'background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted);'}
  >
    <Rocket size={16} class="shrink-0" style={uploadMode === 'ready' ? 'color: var(--sr-accent)' : ''} />
    <div class="min-w-0">
      <div class="sr-font-display text-xs font-semibold">Pronto → Direto pro YouTube</div>
      <div class="text-[10px] opacity-80">Pula edição de vídeo</div>
    </div>
  </button>

  <button
    type="button"
    onclick={() => (uploadMode = 'edit_only')}
    class="sr-spring flex cursor-pointer items-center gap-2.5 rounded-2xl px-3.5 py-2.5 text-left"
    style={uploadMode === 'edit_only'
      ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent); color: var(--sr-text);'
      : 'background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted);'}
  >
    <FolderDown size={16} class="shrink-0" style={uploadMode === 'edit_only' ? 'color: var(--sr-accent)' : ''} />
    <div class="min-w-0">
      <div class="sr-font-display text-xs font-semibold">Só editar → Salvar local</div>
      <div class="text-[10px] opacity-80">Não envia para o YouTube</div>
    </div>
  </button>
</div>
