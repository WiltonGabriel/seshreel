import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
import type {
  AiTestResult,
  AppConfig,
  AudioDeviceInfo,
  DailyQuotaSummary,
  Episode,
  ErrorPayload,
  Game,
  GameInput,
  HealthResponse,
  LiveRecordingStatus,
  LogEvent,
  ObsConnectionInfo,
  ObsSceneSetupResult,
  RunningProcessCandidate,
  SaveSettingsSecrets,
  SmartPauseStatus,
  SystemDiagnosticsInfo,
  UploadProcessingMode,
  VideoFormatOverride,
  YoutubeAuthStatus,
  YoutubePrivacy
} from './types';

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export class ApiError extends Error {
  payload: ErrorPayload | null;
  constructor(message: string, payload: ErrorPayload | null = null) {
    super(message);
    this.payload = payload;
  }
}

async function tauriCall<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    if (err && typeof err === 'object' && 'root_cause' in err) {
      const payload = err as ErrorPayload;
      throw new ApiError(payload.root_cause, payload);
    }
    throw new ApiError(typeof err === 'string' ? err : 'Erro interno');
  }
}

async function httpRequest<T>(url: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url, {
    headers: { 'Content-Type': 'application/json', ...(init?.headers ?? {}) },
    ...init
  });
  if (!res.ok) {
    let payload: ErrorPayload | null = null;
    try {
      payload = (await res.json()) as ErrorPayload;
    } catch {
      // non-JSON error
    }
    throw new ApiError(payload?.root_cause ?? `HTTP ${res.status}`, payload);
  }
  if (res.status === 204) {
    return undefined as T;
  }
  return (await res.json()) as T;
}

export const api = {
  health: () =>
    isTauri() ? tauriCall<HealthResponse>('get_health') : httpRequest<HealthResponse>('/api/health'),

  systemInfo: () =>
    isTauri()
      ? tauriCall<SystemDiagnosticsInfo>('get_system_info')
      : httpRequest<SystemDiagnosticsInfo>('/api/system/info'),

  listGames: () =>
    isTauri() ? tauriCall<Game[]>('list_games') : httpRequest<Game[]>('/api/games'),

  createGame: (input: GameInput) =>
    isTauri()
      ? tauriCall<Game>('create_game', { input })
      : httpRequest<Game>('/api/games', { method: 'POST', body: JSON.stringify(input) }),

  updateGame: (id: number, input: GameInput) =>
    isTauri()
      ? tauriCall<Game>('update_game', { id, input })
      : httpRequest<Game>(`/api/games/${id}`, { method: 'PUT', body: JSON.stringify(input) }),

  deleteGame: (id: number) =>
    isTauri()
      ? tauriCall<void>('delete_game', { id })
      : httpRequest<void>(`/api/games/${id}`, { method: 'DELETE' }),

  runningProcesses: () =>
    isTauri()
      ? tauriCall<RunningProcessCandidate[]>('list_processes')
      : httpRequest<RunningProcessCandidate[]>('/api/games/processes'),

  queue: () =>
    isTauri()
      ? tauriCall<{ recording: LiveRecordingStatus; smart_pause?: SmartPauseStatus; items: Episode[] }>('get_queue')
      : httpRequest<{ recording: LiveRecordingStatus; smart_pause?: SmartPauseStatus; items: Episode[] }>('/api/queue'),

  stopRecording: () =>
    isTauri()
      ? tauriCall<{ stopped: boolean }>('stop_recording')
      : httpRequest<{ stopped: boolean }>('/api/recording/stop', { method: 'POST' }),

  history: () =>
    isTauri() ? tauriCall<Episode[]>('get_history') : httpRequest<Episode[]>('/api/history'),

  quota: () =>
    isTauri() ? tauriCall<DailyQuotaSummary>('get_quota') : httpRequest<DailyQuotaSummary>('/api/quota'),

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

  getSettings: () =>
    isTauri()
      ? tauriCall<{ config: AppConfig; secrets_configured: string[] }>('get_settings')
      : httpRequest<{ config: AppConfig; secrets_configured: string[] }>('/api/settings'),

  saveSettings: (config: AppConfig, secrets?: SaveSettingsSecrets) => {
    const payload = {
      config,
      obs_password: secrets?.obsPassword || null,
      ai_api_key: secrets?.aiApiKey || null,
      webhook_url: secrets?.webhookUrl || null
    };
    return isTauri()
      ? tauriCall<{ config: AppConfig; secrets_configured: string[] }>('save_settings', payload)
      : httpRequest<{ config: AppConfig; secrets_configured: string[] }>('/api/settings', {
          method: 'PUT',
          body: JSON.stringify(payload)
        });
  },

  testObs: (host: string, port: number, password?: string, silent = false) =>
    isTauri()
      ? tauriCall<ObsConnectionInfo>('test_obs', {
          host,
          port,
          password: password || null,
          silent
        })
      : httpRequest<ObsConnectionInfo>('/api/settings/test-obs', {
          method: 'POST',
          body: JSON.stringify({ host, port, password: password || null, silent })
        }),

  testAi: (config: AppConfig['ai'], apiKey?: string) =>
    isTauri()
      ? tauriCall<AiTestResult>('test_ai', {
          config,
          api_key: apiKey || null
        })
      : httpRequest<AiTestResult>('/api/settings/test-ai', {
          method: 'POST',
          body: JSON.stringify({ config, api_key: apiKey || null })
        }),

  listAiModels: (config: AppConfig['ai'], apiKey?: string) =>
    isTauri()
      ? tauriCall<string[]>('list_ai_models', {
          config,
          api_key: apiKey || null
        })
      : httpRequest<{ models: string[] }>('/api/settings/ai-models', {
          method: 'POST',
          body: JSON.stringify({ config, api_key: apiKey || null })
        }).then((r) => r.models),

  setupObsScene: (config: AppConfig['obs']) =>
    isTauri()
      ? tauriCall<ObsSceneSetupResult>('setup_obs_scene', { config })
      : httpRequest<ObsSceneSetupResult>('/api/settings/setup-obs-scene', {
          method: 'POST',
          body: JSON.stringify(config)
        }),

  startRecording: (gameId: number) =>
    isTauri()
      ? tauriCall<{ started: boolean; session_id: string }>('start_manual_recording', {
          game_id: gameId
        })
      : httpRequest<{ started: boolean; session_id: string }>('/api/recording/start', {
          method: 'POST',
          body: JSON.stringify({ game_id: gameId })
        }),

  retryEpisode: (id: string) =>
    isTauri()
      ? tauriCall<{ queued: boolean }>('retry_episode', { id })
      : httpRequest<{ queued: boolean }>(`/api/episodes/${id}/retry`, { method: 'POST' }),

  publishWithoutAi: (id: string) =>
    isTauri()
      ? tauriCall<{ queued: boolean }>('publish_without_ai', { id })
      : httpRequest<{ queued: boolean }>(`/api/episodes/${id}/publish-without-ai`, {
          method: 'POST'
        }),

  gameMemory: (id: number) =>
    isTauri()
      ? tauriCall<Episode | null>('get_game_memory', { id })
      : httpRequest<Episode | null>(`/api/games/${id}/memory`),

  openGameFolder: (id: number) =>
    isTauri()
      ? tauriCall<{ opened: boolean; path: string }>('open_game_folder', { id })
      : httpRequest<{ opened: boolean; path: string }>(`/api/games/${id}/open-folder`, {
          method: 'POST'
        }),

  clearLogs: () =>
    isTauri()
      ? tauriCall<{ deleted: number }>('clear_logs')
      : httpRequest<{ deleted: number }>('/api/logs', { method: 'DELETE' }),

  listAudioDevices: () =>
    isTauri()
      ? tauriCall<AudioDeviceInfo[]>('list_audio_devices')
      : httpRequest<AudioDeviceInfo[]>('/api/settings/audio-devices'),

  approveEpisode: (id: string, title?: string, description?: string) =>
    isTauri()
      ? tauriCall<{ approved: boolean }>('approve_episode', {
          id,
          title: title ?? null,
          description: description ?? null
        })
      : httpRequest<{ approved: boolean }>(`/api/episodes/${id}/approve`, {
          method: 'POST',
          body: JSON.stringify({ title: title ?? null, description: description ?? null })
        }),

  testNotification: (config: AppConfig['notifications'], webhookUrl?: string) =>
    isTauri()
      ? tauriCall<{ message: string }>('test_notification', {
          config,
          webhook_url: webhookUrl || null
        })
      : httpRequest<{ message: string }>('/api/settings/test-notification', {
          method: 'POST',
          body: JSON.stringify({ config, webhook_url: webhookUrl || null })
        }),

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

  importVideo: (params: {
    filePath: string;
    gameId?: number | null;
    userContext?: string;
    videoFormat?: VideoFormatOverride;
    copyIntoImports?: boolean;
    uploadMode?: UploadProcessingMode;
    useAi?: boolean;
    customTitle?: string;
    customThumbnailPath?: string | null;
    skipThumbnail?: boolean;
    privacyOverride?: YoutubePrivacy | null;
    reviewBeforePublish?: boolean | null;
  }) =>
    isTauri()
      ? tauriCall<{ imported: boolean; episode_id: string }>('import_video', {
          file_path: params.filePath,
          game_id: params.gameId ?? null,
          user_context: params.userContext ?? null,
          video_format: params.videoFormat ?? 'auto',
          copy_into_imports: params.copyIntoImports ?? false,
          upload_mode: params.uploadMode ?? 'raw',
          use_ai: params.useAi ?? true,
          custom_title: params.customTitle ?? null,
          custom_thumbnail_path: params.customThumbnailPath ?? null,
          skip_thumbnail: params.skipThumbnail ?? false,
          privacy_override: params.privacyOverride ?? null,
          review_before_publish: params.reviewBeforePublish ?? null
        })
      : httpRequest<{ imported: boolean; episode_id: string }>('/api/videos/import', {
          method: 'POST',
          body: JSON.stringify({
            file_path: params.filePath,
            game_id: params.gameId ?? null,
            user_context: params.userContext ?? null,
            video_format: params.videoFormat ?? 'auto',
            copy_into_imports: params.copyIntoImports ?? false,
            upload_mode: params.uploadMode ?? 'raw',
            use_ai: params.useAi ?? true,
            custom_title: params.customTitle ?? null,
            custom_thumbnail_path: params.customThumbnailPath ?? null,
            skip_thumbnail: params.skipThumbnail ?? false,
            privacy_override: params.privacyOverride ?? null,
            review_before_publish: params.reviewBeforePublish ?? null
          })
        }),

  async uploadVideoFile(
    file: File,
    params: {
      gameId?: number | null;
      userContext?: string;
      videoFormat?: VideoFormatOverride;
      uploadMode?: UploadProcessingMode;
      useAi?: boolean;
      customTitle?: string;
      skipThumbnail?: boolean;
      privacyOverride?: YoutubePrivacy | null;
      reviewBeforePublish?: boolean | null;
    }
  ): Promise<{ imported: boolean; episode_id: string }> {
    const res = await fetch('/api/videos/upload', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/octet-stream',
        'X-Filename': file.name,
        'X-Game-Id': params.gameId ? String(params.gameId) : '',
        'X-Context': params.userContext ?? '',
        'X-Video-Format': params.videoFormat ?? 'auto',
        'X-Upload-Mode': params.uploadMode ?? 'raw',
        'X-Use-Ai': params.useAi === false ? 'false' : 'true',
        'X-Custom-Title': params.customTitle ?? '',
        'X-Skip-Thumbnail': params.skipThumbnail ? 'true' : 'false',
        'X-Privacy': params.privacyOverride ?? '',
        'X-Review':
          params.reviewBeforePublish == null ? '' : params.reviewBeforePublish ? 'true' : 'false'
      },
      body: file
    });
    if (!res.ok) {
      let payload: ErrorPayload | null = null;
      try {
        payload = (await res.json()) as ErrorPayload;
      } catch {
        // non-JSON
      }
      throw new ApiError(payload?.root_cause ?? `HTTP ${res.status}`, payload);
    }
    return (await res.json()) as { imported: boolean; episode_id: string };
  },

  youtubeStatus: () =>
    isTauri()
      ? tauriCall<YoutubeAuthStatus>('get_youtube_status')
      : httpRequest<YoutubeAuthStatus>('/api/youtube/status'),

  saveYoutubeCredentials: (params: {
    clientJson?: string;
    clientId?: string;
    clientSecret?: string;
  }) =>
    isTauri()
      ? tauriCall<YoutubeAuthStatus>('save_youtube_credentials', {
          client_json: params.clientJson ?? null,
          client_id: params.clientId ?? null,
          client_secret: params.clientSecret ?? null
        })
      : httpRequest<YoutubeAuthStatus>('/api/youtube/credentials', {
          method: 'POST',
          body: JSON.stringify({
            client_json: params.clientJson ?? null,
            client_id: params.clientId ?? null,
            client_secret: params.clientSecret ?? null
          })
        }),

  startYoutubeAuth: () =>
    isTauri()
      ? tauriCall<YoutubeAuthStatus>('start_youtube_auth')
      : httpRequest<YoutubeAuthStatus>('/api/youtube/auth/start', { method: 'POST' }),

  disconnectYoutube: () =>
    isTauri()
      ? tauriCall<{ disconnected: boolean }>('disconnect_youtube')
      : httpRequest<{ disconnected: boolean }>('/api/youtube/disconnect', { method: 'POST' }),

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
    void listen<LogEvent>('seshreel://log', (ev) => {
      onEvent(ev.payload);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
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

export function formatTimer(totalSecs: number): string {
  const s = Math.max(0, Math.floor(totalSecs));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  return [h, m, sec].map((v) => String(v).padStart(2, '0')).join(':');
}

export function formatGb(gb: number): string {
  return `${gb.toFixed(gb >= 100 ? 0 : 1).replace('.', ',')} GB`;
}
