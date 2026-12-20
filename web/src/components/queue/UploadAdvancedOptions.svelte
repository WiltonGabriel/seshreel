<script lang="ts">
  import { ImagePlus } from 'lucide-svelte';
  import { api, isTauri } from '../../lib/api';
  import type { AppConfig, UploadProcessingMode, YoutubePrivacy } from '../../lib/types';
  import ToggleSwitch from '../common/ToggleSwitch.svelte';

  interface Props {
    config: AppConfig;
    uploadMode: UploadProcessingMode;
    useAi: boolean;
    thumbMode: 'auto' | 'custom' | 'none';
    customThumbPath: string | null;
    privacyOv: '' | YoutubePrivacy;
    reviewBeforePublish: boolean | null;
    effectivePreview: 'short' | 'long' | 'auto';
    shortMaxSecs: number;
    requireVert: boolean;
  }

  let {
    config,
    uploadMode,
    useAi = $bindable(),
    thumbMode = $bindable(),
    customThumbPath = $bindable(),
    privacyOv = $bindable(),
    reviewBeforePublish = $bindable(),
    effectivePreview,
    shortMaxSecs,
    requireVert
  }: Props = $props();

  async function pickCustomThumbnail() {
    const path = await api.pickFile(['png', 'jpg', 'jpeg', 'webp']);
    if (path) {
      customThumbPath = path;
      thumbMode = 'custom';
    }
  }
</script>

<div class="grid gap-3 rounded-2xl p-4 sm:grid-cols-2" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
  <div class="flex items-center justify-between gap-2">
    <div>
      <div class="sr-font-display text-xs font-semibold">Usar IA (título, descrição e capa)</div>
      <div class="text-[10px]" style="color: var(--sr-text-muted)">
        Desative para subir direto com título manual
      </div>
    </div>
    <ToggleSwitch checked={useAi} label="Usar IA" onChange={(v) => (useAi = v)} />
  </div>

  {#if uploadMode !== 'edit_only'}
    <div class="flex items-center justify-between gap-2">
      <div>
        <div class="sr-font-display text-xs font-semibold">Revisar antes de publicar</div>
        <div class="text-[10px]" style="color: var(--sr-text-muted)">
          Pausa na fila para aprovar antes do upload
        </div>
      </div>
      <ToggleSwitch
        checked={reviewBeforePublish ?? config.rules.review_before_publish}
        label="Revisar antes de publicar"
        onChange={(v) => (reviewBeforePublish = v)}
      />
    </div>
  {/if}

  <div class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
    <span class="sr-font-display font-semibold">Capa (Thumbnail)</span>
    <div class="flex flex-wrap items-center gap-1.5">
      <button
        type="button"
        onclick={() => (thumbMode = 'auto')}
        class="sr-spring cursor-pointer rounded-full px-3 py-1 text-[11px] font-semibold"
        style={thumbMode === 'auto'
          ? 'background: var(--sr-accent); color: #fff;'
          : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
      >
        Automática
      </button>
      {#if isTauri()}
        <button
          type="button"
          onclick={pickCustomThumbnail}
          class="sr-spring flex cursor-pointer items-center gap-1 rounded-full px-3 py-1 text-[11px] font-semibold"
          style={thumbMode === 'custom'
            ? 'background: var(--sr-accent); color: #fff;'
            : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
        >
          <ImagePlus size={11} />
          {customThumbPath ? 'Trocar imagem' : 'Imagem pronta'}
        </button>
      {/if}
      <button
        type="button"
        onclick={() => {
          thumbMode = 'none';
          customThumbPath = null;
        }}
        class="sr-spring cursor-pointer rounded-full px-3 py-1 text-[11px] font-semibold"
        style={thumbMode === 'none'
          ? 'background: var(--sr-accent); color: #fff;'
          : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
      >
        Sem capa
      </button>
    </div>
    {#if thumbMode === 'custom' && customThumbPath}
      <span class="sr-font-mono truncate text-[10px]">{customThumbPath}</span>
    {/if}
  </div>

  {#if uploadMode !== 'edit_only'}
    <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold">Privacidade no YouTube</span>
      <select
        bind:value={privacyOv}
        class="rounded-xl px-3 py-1.5 text-xs outline-none"
        style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
      >
        <option value="">Padrão global ({config.destination.youtube_privacy === 'unlisted' ? 'Não listado' : 'Privado'})</option>
        <option value="private">Privado</option>
        <option value="unlisted">Não listado</option>
      </select>
    </label>
  {/if}

  <div class="sm:col-span-2 text-[11px]" style="color: var(--sr-text-muted)">
    {#if effectivePreview === 'short'}
      Formato: <strong>Curto</strong> (#Shorts automático + thumbnail {config.editing?.short_thumbnail_style ?? config.thumbnail?.style ?? 'editorial'})
    {:else if effectivePreview === 'long'}
      Formato: <strong>Longo</strong> (capítulos automáticos + thumbnail {config.thumbnail?.style ?? 'editorial'})
    {:else}
      Formato automático: curto se ≤ {shortMaxSecs}s {requireVert ? 'e vertical/quadrado' : ''}
    {/if}
  </div>
</div>
