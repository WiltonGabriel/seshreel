<script lang="ts">
  import {
    CheckCircle2,
    ChevronDown,
    ChevronUp,
    Film,
    FolderDown,
    ImagePlus,
    Rocket,
    SlidersHorizontal,
    Smartphone,
    UploadCloud,
    Wand2
  } from 'lucide-svelte';
  import { api, isTauri } from '../../lib/api';
  import type {
    AppConfig,
    Game,
    UploadProcessingMode,
    VideoFormatOverride,
    YoutubePrivacy
  } from '../../lib/types';
  import ToggleSwitch from '../ToggleSwitch.svelte';

  interface Props {
    games: Game[];
    config: AppConfig;
    compact?: boolean;
    onImported: () => void;
  }

  let { games, config, compact = false, onImported }: Props = $props();

  let uploadMode = $state<UploadProcessingMode>('raw');
  let selectedGameId = $state<number>(0);
  let userContext = $state('');
  let customTitle = $state('');
  let videoFormat = $state<VideoFormatOverride>('auto');
  let useAi = $state(true);
  let thumbMode = $state<'auto' | 'custom' | 'none'>('auto');
  let customThumbPath = $state<string | null>(null);
  let privacyOv = $state<'' | YoutubePrivacy>('');
  let reviewBeforePublish = $state<boolean | null>(null);
  let showAdvanced = $state(false);

  let detectedInfo = $state<{ name: string; durationSecs: number; isShort: boolean; w: number; h: number } | null>(null);
  let dragging = $state(false);
  let uploading = $state(false);
  let notice = $state<string | null>(null);
  let error = $state<string | null>(null);
  let fileInputEl = $state<HTMLInputElement | null>(null);

  const shortMaxSecs = $derived(config.editing?.short_max_duration_secs ?? 180);
  const requireVert = $derived(config.editing?.short_require_vertical ?? true);

  const effectivePreview = $derived.by(() => {
    if (videoFormat === 'short') return 'short';
    if (videoFormat === 'long') return 'long';
    if (detectedInfo) return detectedInfo.isShort ? 'short' : 'long';
    return 'auto';
  });

  const customizedCount = $derived(
    (useAi ? 0 : 1) +
      (thumbMode !== 'auto' ? 1 : 0) +
      (privacyOv !== '' ? 1 : 0) +
      (reviewBeforePublish !== null ? 1 : 0)
  );

  function buildParams() {
    return {
      gameId: selectedGameId > 0 ? selectedGameId : null,
      userContext: userContext.trim() || undefined,
      videoFormat,
      uploadMode,
      useAi,
      customTitle: customTitle.trim() || undefined,
      customThumbnailPath: thumbMode === 'custom' ? customThumbPath : null,
      skipThumbnail: thumbMode === 'none',
      privacyOverride: uploadMode === 'edit_only' ? null : privacyOv || null,
      reviewBeforePublish
    };
  }

  function inspectBrowserVideo(file: File) {
    const url = URL.createObjectURL(file);
    const v = document.createElement('video');
    v.preload = 'metadata';
    v.onloadedmetadata = () => {
      const dur = v.duration || 0;
      const w = v.videoWidth || 0;
      const h = v.videoHeight || 0;
      const isShort = dur > 0 && dur <= shortMaxSecs && (!requireVert || h >= w);
      detectedInfo = { name: file.name, durationSecs: Math.round(dur), isShort, w, h };
      URL.revokeObjectURL(url);
    };
    v.onerror = () => {
      detectedInfo = null;
      URL.revokeObjectURL(url);
    };
    v.src = url;
  }

  async function pickCustomThumbnail() {
    const path = await api.pickFile(['png', 'jpg', 'jpeg', 'webp']);
    if (path) {
      customThumbPath = path;
      thumbMode = 'custom';
    }
  }

  async function handleBrowserFiles(files: FileList | File[]) {
    const list = Array.from(files);
    if (list.length === 0) return;
    uploading = true;
    error = null;
    notice = null;
    inspectBrowserVideo(list[0]);
    const params = buildParams();
    try {
      for (const file of list) {
        await api.uploadVideoFile(file, params);
      }
      notice =
        list.length === 1
          ? 'Vídeo enviado para a fila.'
          : `${list.length} vídeos enviados para a fila.`;
      userContext = '';
      customTitle = '';
      onImported();
    } catch (e) {
      error = e instanceof Error ? e.message : 'Falha ao enviar vídeo.';
    } finally {
      uploading = false;
    }
  }

  async function handlePick() {
    error = null;
    notice = null;
    if (isTauri()) {
      const paths = await api.pickVideoFiles();
      if (paths.length === 0) return;
      uploading = true;
      const params = buildParams();
      try {
        for (const filePath of paths) {
          await api.importVideo({
            filePath,
            ...params,
            copyIntoImports: false
          });
        }
        notice =
          paths.length === 1
            ? 'Vídeo adicionado à fila.'
            : `${paths.length} vídeos adicionados à fila.`;
        userContext = '';
        customTitle = '';
        onImported();
      } catch (e) {
        error = e instanceof Error ? e.message : 'Falha ao importar vídeo.';
      } finally {
        uploading = false;
      }
    } else {
      fileInputEl?.click();
    }
  }

  function handleDrop(e: DragEvent) {
    e.preventDefault();
    dragging = false;
    if (e.dataTransfer?.files?.length) {
      void handleBrowserFiles(e.dataTransfer.files);
    }
  }
</script>

<div
  role="region"
  aria-label="Central de Upload"
  ondragover={(e) => {
    e.preventDefault();
    dragging = true;
  }}
  ondragleave={() => (dragging = false)}
  ondrop={handleDrop}
  class="sr-card rounded-3xl transition-colors {compact ? 'p-5' : 'p-7'}"
  style={dragging
    ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft); border-style: dashed;'
    : 'background: linear-gradient(135deg, var(--sr-accent-soft), var(--sr-surface-low) 62%);'}
>
  <input
    bind:this={fileInputEl}
    type="file"
    accept="video/*"
    multiple
    class="hidden"
    onchange={(e) => {
      const files = (e.currentTarget as HTMLInputElement).files;
      if (files) void handleBrowserFiles(files);
      (e.currentTarget as HTMLInputElement).value = '';
    }}
  />

  <div class="flex flex-col gap-4">
    <div class="flex flex-wrap items-start justify-between gap-4">
      <div class="flex items-center gap-3.5">
        <div
          class="flex h-12 w-12 shrink-0 items-center justify-center rounded-2xl"
          style="background: var(--sr-accent-soft); color: var(--sr-accent); border: 1px solid rgba(109, 93, 252, 0.3);"
        >
          <UploadCloud size={22} />
        </div>
        <div>
          <h1 class="sr-font-display text-xl font-bold tracking-tight">
            Central de Upload
          </h1>
          <p class="text-xs" style="color: var(--sr-text-muted)">
            Arraste um ou vários vídeos aqui, ou clique em escolher. Configure abaixo se é vídeo bruto, pronto ou só edição local.
          </p>
        </div>
      </div>

      <button
        type="button"
        disabled={uploading}
        onclick={handlePick}
        class="sr-spring sr-font-display flex cursor-pointer items-center gap-2 rounded-full px-5 py-2.5 text-sm font-semibold text-white hover:-translate-y-0.5"
        style="background: var(--sr-accent); box-shadow: 0 10px 24px -8px var(--sr-accent-glow);"
      >
        <UploadCloud size={15} />
        <span>{uploading ? 'Enviando…' : 'Escolher vídeo(s)'}</span>
      </button>
    </div>

    <!-- 3-way Upload Processing Mode -->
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

    <div class="grid gap-3 md:grid-cols-[1fr_1.4fr]">
      <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Projeto / Playlist</span>
        <select
          bind:value={selectedGameId}
          class="rounded-xl px-3 py-2 text-xs outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        >
          <option value={0}>Automático (Uploads)</option>
          {#each games as g}
            <option value={g.id}>{g.name}</option>
          {/each}
        </select>
      </label>

      {#if useAi}
        <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
          <span class="sr-font-display font-semibold">Contexto rápido para a IA (opcional)</span>
          <input
            bind:value={userContext}
            placeholder="Ex.: Vistoria da obra na Rua X, bairro Centro"
            class="rounded-xl px-3 py-2 text-xs outline-none"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
          />
        </label>
      {:else}
        <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
          <span class="sr-font-display font-semibold">Título do vídeo (opcional)</span>
          <input
            bind:value={customTitle}
            placeholder="Deixe em branco para usar o nome do projeto"
            class="rounded-xl px-3 py-2 text-xs outline-none"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
          />
        </label>
      {/if}
    </div>

    <!-- Format selector + Advanced toggle -->
    <div class="flex flex-wrap items-center justify-between gap-3 rounded-2xl p-3" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
      <div class="flex flex-wrap items-center gap-1.5">
        <button
          type="button"
          onclick={() => (videoFormat = 'auto')}
          class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-semibold"
          style={videoFormat === 'auto'
            ? 'background: var(--sr-accent); color: #fff;'
            : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
        >
          Automático
        </button>
        <button
          type="button"
          onclick={() => (videoFormat = 'short')}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold"
          style={videoFormat === 'short'
            ? 'background: var(--sr-accent); color: #fff;'
            : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
        >
          <Smartphone size={12} />
          Curto (Shorts / TikTok)
        </button>
        <button
          type="button"
          onclick={() => (videoFormat = 'long')}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold"
          style={videoFormat === 'long'
            ? 'background: var(--sr-accent); color: #fff;'
            : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
        >
          <Film size={12} />
          Longo (YouTube)
        </button>
      </div>

      <button
        type="button"
        onclick={() => (showAdvanced = !showAdvanced)}
        class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-semibold"
        style="background: var(--sr-surface-high); color: var(--sr-text)"
      >
        <SlidersHorizontal size={12} />
        <span>Opções deste envio{customizedCount > 0 ? ` (${customizedCount})` : ''}</span>
        {#if showAdvanced}
          <ChevronUp size={13} />
        {:else}
          <ChevronDown size={13} />
        {/if}
      </button>
    </div>

    {#if showAdvanced}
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
    {/if}

    {#if detectedInfo}
      <p class="text-[11px]" style="color: var(--sr-text-muted)">
        Detectado em <strong>{detectedInfo.name}</strong>: {detectedInfo.durationSecs}s ({detectedInfo.w}×{detectedInfo.h}) →
        <strong>{detectedInfo.isShort ? 'Curto (Shorts/TikTok)' : 'Longo'}</strong>
      </p>
    {/if}

    {#if notice}
      <div class="flex items-center gap-2 rounded-xl px-3.5 py-2 text-xs font-medium" style="background: var(--sr-success-soft); color: var(--sr-success)">
        <CheckCircle2 size={14} />
        <span>{notice}</span>
      </div>
    {/if}
    {#if error}
      <div class="rounded-xl px-3.5 py-2 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
        {error}
      </div>
    {/if}
  </div>
</div>
