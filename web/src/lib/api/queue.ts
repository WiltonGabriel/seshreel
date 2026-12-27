import type {
  DailyQuotaSummary,
  EditingPreset,
  Episode,
  EpisodeLiveProgress,
  ErrorPayload,
  LiveRecordingStatus,
  RecoverableRecording,
  SmartPauseStatus,
  UploadProcessingMode,
  VideoFormatOverride,
  YoutubePrivacy
} from '../types';
import { ApiError, encodeHeader, httpRequest, isTauri, tauriCall } from './transport';

export const queueApi = {
  queue: () =>
    isTauri()
      ? tauriCall<{
          recording: LiveRecordingStatus;
          smart_pause?: SmartPauseStatus;
          items: Episode[];
          completed_today?: Episode[];
          progress?: Record<string, EpisodeLiveProgress>;
        }>('get_queue')
      : httpRequest<{
          recording: LiveRecordingStatus;
          smart_pause?: SmartPauseStatus;
          items: Episode[];
          completed_today?: Episode[];
          progress?: Record<string, EpisodeLiveProgress>;
        }>('/api/queue'),

  startEpisodeNow: (id: string, editingPreset?: EditingPreset | null, userContext?: string | null) =>
    isTauri()
      ? tauriCall<{ started: boolean }>('start_episode_now', {
          id,
          editing_preset: editingPreset ?? null,
          user_context: userContext ?? null
        })
      : httpRequest<{ started: boolean }>(`/api/episodes/${id}/start-now`, {
          method: 'POST',
          body: JSON.stringify({
            editing_preset: editingPreset ?? null,
            user_context: userContext ?? null
          })
        }),

  snoozeEpisode: (id: string, extraSecs = 60) =>
    isTauri()
      ? tauriCall<{ snoozed: boolean }>('snooze_episode', { id, extra_secs: extraSecs })
      : httpRequest<{ snoozed: boolean }>(`/api/episodes/${id}/snooze`, {
          method: 'POST',
          body: JSON.stringify({ extra_secs: extraSecs })
        }),

  skipEpisodeEdit: (id: string) =>
    isTauri()
      ? tauriCall<{ skipped: boolean }>('skip_episode_edit', { id })
      : httpRequest<{ skipped: boolean }>(`/api/episodes/${id}/skip-edit`, { method: 'POST' }),

  toggleEpisodePause: (id: string) =>
    isTauri()
      ? tauriCall<{ paused: boolean }>('toggle_episode_pause', { id })
      : httpRequest<{ paused: boolean }>(`/api/episodes/${id}/toggle-pause`, { method: 'POST' }),

  discardEpisode: (id: string, deleteFile = false) =>
    isTauri()
      ? tauriCall<{ discarded: boolean }>('discard_episode', { id, delete_file: deleteFile })
      : httpRequest<{ discarded: boolean }>(`/api/episodes/${id}/discard`, {
          method: 'POST',
          body: JSON.stringify({ delete_file: deleteFile })
        }),

  openEpisodeFile: (id: string, kind: 'source' | 'edited' | 'final' | 'folder' = 'source') =>
    isTauri()
      ? tauriCall<{ opened: boolean }>('open_episode_file', { id, kind })
      : httpRequest<{ opened: boolean }>(`/api/episodes/${id}/open-file`, {
          method: 'POST',
          body: JSON.stringify({ kind })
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

  setRecordingEnabled: (enabled: boolean) =>
    isTauri()
      ? tauriCall<{ recording_enabled: boolean }>('set_recording_enabled', { enabled })
      : httpRequest<{ recording_enabled: boolean }>('/api/recording/enabled', {
          method: 'POST',
          body: JSON.stringify({ enabled })
        }),

  cancelRecording: (deleteFile = false) =>
    isTauri()
      ? tauriCall<{ cancelled: boolean }>('cancel_recording', { delete_file: deleteFile })
      : httpRequest<{ cancelled: boolean }>('/api/recording/cancel', {
          method: 'POST',
          body: JSON.stringify({ delete_file: deleteFile })
        }),

  stopRecording: () =>
    isTauri()
      ? tauriCall<{ stopped: boolean }>('stop_recording')
      : httpRequest<{ stopped: boolean }>('/api/recording/stop', { method: 'POST' }),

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

  history: () =>
    isTauri() ? tauriCall<Episode[]>('get_history') : httpRequest<Episode[]>('/api/history'),

  quota: () =>
    isTauri() ? tauriCall<DailyQuotaSummary>('get_quota') : httpRequest<DailyQuotaSummary>('/api/quota'),

  scanRecoverableRecordings: () =>
    isTauri()
      ? tauriCall<RecoverableRecording[]>('scan_recoverable_recordings')
      : httpRequest<RecoverableRecording[]>('/api/recovery/orphans'),

  openRecoverableFile: (filePath: string) =>
    isTauri()
      ? tauriCall<{ opened: boolean }>('open_recoverable_file', { file_path: filePath })
      : httpRequest<{ opened: boolean }>('/api/recovery/open', {
          method: 'POST',
          body: JSON.stringify({ file_path: filePath })
        }),

  deleteRecoverableFile: (filePath: string) =>
    isTauri()
      ? tauriCall<{ deleted: boolean }>('delete_recoverable_file', { file_path: filePath })
      : httpRequest<{ deleted: boolean }>('/api/recovery/delete', {
          method: 'POST',
          body: JSON.stringify({ file_path: filePath })
        }),

  mergeRecoverableRecordings: (params: {
    filePaths: string[];
    gameId?: number | null;
    deleteOriginals?: boolean;
  }) =>
    isTauri()
      ? tauriCall<{ merged: boolean; episode_id: string }>('merge_recoverable_recordings', {
          file_paths: params.filePaths,
          game_id: params.gameId ?? null,
          delete_originals: params.deleteOriginals ?? false
        })
      : httpRequest<{ merged: boolean; episode_id: string }>('/api/recovery/merge', {
          method: 'POST',
          body: JSON.stringify({
            file_paths: params.filePaths,
            game_id: params.gameId ?? null,
            delete_originals: params.deleteOriginals ?? false
          })
        }),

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
        'X-Filename': encodeHeader(file.name),
        'X-Game-Id': params.gameId ? String(params.gameId) : '',
        'X-Context': encodeHeader(params.userContext ?? ''),
        'X-Video-Format': params.videoFormat ?? 'auto',
        'X-Upload-Mode': params.uploadMode ?? 'raw',
        'X-Use-Ai': params.useAi === false ? 'false' : 'true',
        'X-Custom-Title': encodeHeader(params.customTitle ?? ''),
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
  }
};
