<script lang="ts">
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import {
    CheckCircle2,
    ChevronDown,
    ChevronUp,
    Film,
    SlidersHorizontal,
    Smartphone,
    UploadCloud
  } from 'lucide-svelte';
  import { onMount } from 'svelte';
  import { api, isTauri } from '../../lib/api';
  import { isVideoPath, probeBrowserVideo, type DetectedVideoInfo } from '../../lib/videoProbe';
  import type {
    AppConfig,
    Game,
    UploadProcessingMode,
    VideoFormatOverride,
    YoutubePrivacy
  } from '../../lib/types';
  import UploadAdvancedOptions from './UploadAdvancedOptions.svelte';
  import UploadModeSelector from './UploadModeSelector.svelte';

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

  let detectedInfo = $state<DetectedVideoInfo | null>(null);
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

  async function importTauriPaths(paths: string[]) {
    const valid = paths.filter(isVideoPath);
    if (valid.length === 0) {
      error = 'Nenhum arquivo de vídeo válido selecionado (.mp4, .mkv, .mov, .webm, .m4v).';
      return;
    }
    uploading = true;
    error = null;
    notice = null;
    const params = buildParams();
    let succeeded = 0;
    const failures: string[] = [];
    try {
      for (const filePath of valid) {
        try {
          await api.importVideo({ filePath, ...params, copyIntoImports: false });
          succeeded += 1;
        } catch (e) {
          const base = filePath.split(/[\\/]/).pop() ?? filePath;
          failures.push(`${base}: ${e instanceof Error ? e.message : 'erro'}`);
        }
      }
      if (succeeded > 0) {
        notice =
          succeeded === 1
            ? 'Vídeo adicionado à fila.'
            : `${succeeded} vídeos adicionados à fila.`;
        userContext = '';
        customTitle = '';
        onImported();
      }
      if (failures.length > 0) {
        error = `Falha em ${failures.length} arquivo(s): ${failures.join('; ')}`;
      }
    } finally {
      uploading = false;
    }
  }

  async function handleBrowserFiles(files: FileList | File[]) {
    const list = Array.from(files).filter((f) => f.type.startsWith('video/') || isVideoPath(f.name));
    if (list.length === 0) {
      error = 'Nenhum arquivo de vídeo válido selecionado.';
      return;
    }
    uploading = true;
    error = null;
    notice = null;
    probeBrowserVideo(list[0], shortMaxSecs, requireVert, (info) => (detectedInfo = info));
    const params = buildParams();
    let succeeded = 0;
    const failures: string[] = [];
    try {
      for (const file of list) {
        try {
          await api.uploadVideoFile(file, params);
          succeeded += 1;
        } catch (e) {
          failures.push(`${file.name}: ${e instanceof Error ? e.message : 'erro'}`);
        }
      }
      if (succeeded > 0) {
        notice =
          succeeded === 1
            ? 'Vídeo enviado para a fila.'
            : `${succeeded} vídeos enviados para a fila.`;
        userContext = '';
        customTitle = '';
        onImported();
      }
      if (failures.length > 0) {
        error = `Falha em ${failures.length} arquivo(s): ${failures.join('; ')}`;
      }
    } finally {
      uploading = false;
    }
  }

  async function handlePick() {
    error = null;
    notice = null;
    if (isTauri()) {
      const paths = await api.pickVideoFiles();
      if (paths.length > 0) {
        await importTauriPaths(paths);
      }
    } else {
      fileInputEl?.click();
    }
  }

  function handleDrop(e: DragEvent) {
    e.preventDefault();
    dragging = false;
    if (!isTauri() && e.dataTransfer?.files?.length) {
      void handleBrowserFiles(e.dataTransfer.files);
    }
  }

  function handleDragLeave(e: DragEvent) {
    const target = e.currentTarget as HTMLElement | null;
    const related = e.relatedTarget as Node | null;
    if (!target || !related || !target.contains(related)) {
      dragging = false;
    }
  }

  onMount(() => {
    if (!isTauri()) return;
    let disposed = false;
    let unlisten: (() => void) | null = null;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === 'over' || event.payload.type === 'enter') {
          dragging = true;
        } else if (event.payload.type === 'leave') {
          dragging = false;
        } else if (event.payload.type === 'drop') {
          dragging = false;
          void importTauriPaths(event.payload.paths);
        }
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => {
        // ignore if webview drag-drop API unavailable
      });
    return () => {
      disposed = true;
      unlisten?.();
    };
  });
</script>

<div
  role="region"
  aria-label="Central de Upload"
  ondragover={(e) => {
    e.preventDefault();
    dragging = true;
  }}
  ondragleave={handleDragLeave}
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
          <h1 class="sr-font-display text-xl font-bold tracking-tight">Central de Upload</h1>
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

    <UploadModeSelector bind:uploadMode />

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
      <UploadAdvancedOptions
        {config}
        {uploadMode}
        bind:useAi
        bind:thumbMode
        bind:customThumbPath
        bind:privacyOv
        bind:reviewBeforePublish
        {effectivePreview}
        {shortMaxSecs}
        {requireVert}
      />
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
