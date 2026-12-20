import { listen } from '@tauri-apps/api/event';
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
import type { HealthResponse, LogEvent, SystemDiagnosticsInfo } from '../types';
import { ApiError, httpRequest, isTauri, tauriCall } from './transport';

export const systemApi = {
  health: () =>
    isTauri() ? tauriCall<HealthResponse>('get_health') : httpRequest<HealthResponse>('/api/health'),

  systemInfo: () =>
    isTauri()
      ? tauriCall<SystemDiagnosticsInfo>('get_system_info')
      : httpRequest<SystemDiagnosticsInfo>('/api/system/info'),

  logs: (params: { level?: string; module?: string; search?: string; limit?: number }) => {
    if (isTauri()) {
      return tauriCall<LogEvent[]>('get_logs', {
        level: params.level ?? null,
        module: params.module ?? null,
        search: params.search ?? null,
        limit: params.limit ?? 200
      });
    }
    const q = new URLSearchParams();
    if (params.level && params.level !== 'all') q.set('level', params.level);
    if (params.module && params.module !== 'all') q.set('module', params.module);
    if (params.search?.trim()) q.set('search', params.search.trim());
    if (params.limit) q.set('limit', String(params.limit));
    return httpRequest<LogEvent[]>(`/api/logs?${q.toString()}`);
  },

  clearLogs: () =>
    isTauri()
      ? tauriCall<{ deleted: number }>('clear_logs')
      : httpRequest<{ deleted: number }>('/api/logs', { method: 'DELETE' }),

  installFfmpeg: () =>
    isTauri()
      ? tauriCall<{ installed: boolean; bin_dir: string }>('install_ffmpeg')
      : httpRequest<{ installed: boolean; bin_dir: string }>('/api/system/install-ffmpeg', {
          method: 'POST'
        }),

  cleanupUploadedFiles: () =>
    isTauri()
      ? tauriCall<{ removed_count: number; freed_bytes: number; freed_gb: number }>('cleanup_uploaded_files')
      : httpRequest<{ removed_count: number; freed_bytes: number; freed_gb: number }>(
          '/api/storage/cleanup-uploaded',
          { method: 'POST' }
        ),

  async pickDirectory(): Promise<string | null> {
    if (!isTauri()) return null;
    const selected = await openDialog({ directory: true, multiple: false });
    return typeof selected === 'string' ? selected : null;
  },

  async pickFile(extensions?: string[]): Promise<string | null> {
    if (!isTauri()) return null;
    const selected = await openDialog({
      directory: false,
      multiple: false,
      filters: extensions ? [{ name: 'Arquivos', extensions }] : undefined
    });
    return typeof selected === 'string' ? selected : null;
  },

  async pickVideoFiles(): Promise<string[]> {
    if (!isTauri()) return [];
    const selected = await openDialog({
      directory: false,
      multiple: true,
      filters: [{ name: 'Vídeos', extensions: ['mp4', 'mkv', 'mov', 'webm', 'm4v'] }]
    });
    if (Array.isArray(selected)) return selected.filter((s): s is string => typeof s === 'string');
    if (typeof selected === 'string') return [selected];
    return [];
  },

  async getDiagnosticsText(): Promise<string> {
    if (isTauri()) {
      return tauriCall<string>('get_diagnostics_text');
    }
    const res = await fetch('/api/diagnostics/text');
    if (!res.ok) throw new ApiError('Falha ao gerar texto de diagnóstico');
    return res.text();
  },

  async exportDiagnostics(): Promise<string | null> {
    if (isTauri()) {
      const targetPath = await saveDialog({
        defaultPath: 'seshreel-diagnostics.zip',
        filters: [{ name: 'Pacote ZIP', extensions: ['zip'] }]
      });
      if (!targetPath) return null;
      await tauriCall<{ saved: boolean; path: string }>('save_diagnostics_to_path', {
        path: targetPath
      });
      return targetPath;
    }

    const res = await fetch('/api/diagnostics/export');
    if (!res.ok) throw new ApiError('Falha ao exportar diagnóstico');
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'seshreel-diagnostics.zip';
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
    return 'seshreel-diagnostics.zip';
  }
};

export function subscribeLogs(onEvent: (event: LogEvent) => void): () => void {
  if (isTauri()) {
    let unlisten: (() => void) | null = null;
    let disposed = false;
    void listen<LogEvent>('seshreel://log', (ev) => {
      onEvent(ev.payload);
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlisten = fn;
      }
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }

  const es = new EventSource('/api/logs/stream');
  es.onmessage = (ev) => {
    try {
      onEvent(JSON.parse(ev.data) as LogEvent);
    } catch {
      // ignore malformed event
    }
  };
  return () => es.close();
}
