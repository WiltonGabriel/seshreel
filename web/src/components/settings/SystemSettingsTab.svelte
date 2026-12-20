<script lang="ts">
  import type { SystemDiagnosticsInfo } from '../../lib/types';
  import DiagnosticsExportMenu from '../common/DiagnosticsExportMenu.svelte';

  interface Props {
    sysInfo: SystemDiagnosticsInfo | null;
    installingFfmpeg: boolean;
    ffmpegNotice: string | null;
    ffmpegError: string | null;
    onInstallFfmpeg: () => void;
  }

  let { sysInfo, installingFfmpeg, ffmpegNotice, ffmpegError, onInstallFfmpeg }: Props = $props();
</script>

<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
  <div class="rounded-2xl p-4" style="background: var(--sr-surface-low)">
    <span class="block text-xs" style="color: var(--sr-text-muted)">Versão</span>
    <span class="sr-font-mono text-lg font-semibold">v{sysInfo?.version ?? '0.1.0'}</span>
  </div>
  <div class="rounded-2xl p-4" style="background: var(--sr-surface-low)">
    <span class="block text-xs" style="color: var(--sr-text-muted)">Plataforma</span>
    <span class="sr-font-mono text-sm font-semibold">{sysInfo ? `${sysInfo.os} / ${sysInfo.arch}` : '--'}</span>
  </div>
  <div class="rounded-2xl p-4" style="background: var(--sr-surface-low)">
    <span class="block text-xs" style="color: var(--sr-text-muted)">FFmpeg</span>
    <span class="sr-font-display text-sm font-semibold" style="color: {sysInfo?.ffmpeg_available ? 'var(--sr-success)' : 'var(--sr-warning)'}">
      {sysInfo?.ffmpeg_available ? 'Detectado' : 'Ausente'}
    </span>
  </div>
  <div class="rounded-2xl p-4" style="background: var(--sr-surface-low)">
    <span class="block text-xs" style="color: var(--sr-text-muted)">FFprobe</span>
    <span class="sr-font-display text-sm font-semibold" style="color: {sysInfo?.ffprobe_available ? 'var(--sr-success)' : 'var(--sr-warning)'}">
      {sysInfo?.ffprobe_available ? 'Detectado' : 'Ausente'}
    </span>
  </div>
</div>

{#if sysInfo}
  <div class="grid gap-3 sm:grid-cols-2">
    <div class="rounded-2xl p-4" style="background: var(--sr-surface-low)">
      <span class="block text-xs" style="color: var(--sr-text-muted)">Dados</span>
      <span class="sr-font-mono mt-1 block break-all text-xs">{sysInfo.data_dir}</span>
    </div>
    <div class="rounded-2xl p-4" style="background: var(--sr-surface-low)">
      <span class="block text-xs" style="color: var(--sr-text-muted)">Logs</span>
      <span class="sr-font-mono mt-1 block break-all text-xs">{sysInfo.logs_dir}</span>
    </div>
  </div>
{/if}

{#if sysInfo && (!sysInfo.ffmpeg_available || !sysInfo.ffprobe_available)}
  <div class="flex flex-wrap items-center justify-between gap-4 rounded-2xl p-5" style="background: var(--sr-warning-soft); border: 1px solid var(--sr-warning)">
    <span class="text-sm" style="color: var(--sr-warning)">FFmpeg / FFprobe ausente</span>
    <button
      type="button"
      onclick={onInstallFfmpeg}
      disabled={installingFfmpeg}
      class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2.5 text-xs font-semibold text-white"
      style="background: var(--sr-accent)"
    >
      {installingFfmpeg ? 'Baixando…' : 'Baixar FFmpeg portátil'}
    </button>
  </div>
{/if}
{#if ffmpegNotice}
  <div class="rounded-2xl p-4 text-xs" style="background: var(--sr-success-soft); color: var(--sr-success)">
    {ffmpegNotice}
  </div>
{/if}
{#if ffmpegError}
  <div class="rounded-2xl p-4 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
    {ffmpegError}
  </div>
{/if}

<div class="flex flex-wrap items-center justify-between gap-4 rounded-2xl p-5" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
  <span class="text-sm">Pacote sanitizado sem tokens ou senhas</span>
  <DiagnosticsExportMenu />
</div>
