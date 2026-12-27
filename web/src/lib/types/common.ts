export type NavTab = 'fila' | 'jogos' | 'cota' | 'historico' | 'logs' | 'ajustes' | 'wizard';
export type ThemePreference = 'light' | 'dark' | 'system';
export type LanguagePreference = 'auto' | 'pt-BR' | 'en';
export type DestinationMode = 'local' | 'youtube';
export type AppMode = 'obs' | 'creator' | 'both';
export type YoutubePrivacy = 'private' | 'unlisted' | 'public';
export type StorageLimitAction = 'warn' | 'pause' | 'cleanup_uploaded';
export type PostRecordEditMode = 'auto_delay' | 'wait_confirmation';
export type AfkRecordingAction = 'notify' | 'stop';
export type VideoFormatOverride = 'auto' | 'short' | 'long';
export type UploadProcessingMode = 'raw' | 'ready' | 'edit_only';
export type AppKind = 'game' | 'app';
export type EditingPreset = 'none' | 'basic' | 'polished' | 'ai_directed';
export type ThumbnailStyle = 'clean' | 'episode' | 'editorial' | 'ai_generated';
export type LogLevel = 'trace' | 'debug' | 'info' | 'warn' | 'error';
export type FolderLayout = 'app_root' | 'by_game' | 'by_game_date' | 'by_date';

export interface ErrorPayload {
  module: string;
  code: string;
  root_cause: string;
  suggested_action: string;
}
