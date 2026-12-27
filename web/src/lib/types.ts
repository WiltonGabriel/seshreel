export type NavTab = 'fila' | 'jogos' | 'cota' | 'historico' | 'logs' | 'ajustes' | 'wizard';
export type ThemePreference = 'light' | 'dark' | 'system';
export type LanguagePreference = 'auto' | 'pt-BR' | 'en';
export type DestinationMode = 'local' | 'youtube';
export type AppMode = 'obs' | 'creator' | 'both';
export type YoutubePrivacy = 'private' | 'unlisted' | 'public';
export type StorageLimitAction = 'warn' | 'pause' | 'cleanup_uploaded';
export type PostRecordEditMode = 'auto_delay' | 'wait_confirmation';
export type VideoFormatOverride = 'auto' | 'short' | 'long';
export type UploadProcessingMode = 'raw' | 'ready' | 'edit_only';
export type AppKind = 'game' | 'app';
export type EditingPreset = 'none' | 'basic' | 'polished' | 'ai_directed';
export type ThumbnailStyle = 'clean' | 'episode' | 'editorial' | 'ai_generated';
export type LogLevel = 'trace' | 'debug' | 'info' | 'warn' | 'error';

export interface ErrorPayload {
  module: string;
  code: string;
  root_cause: string;
  suggested_action: string;
}

export interface DiskStatus {
  path: string;
  free_bytes: number;
  total_bytes: number;
  free_gb: number;
  min_guard_gb: number;
  is_low: boolean;
}

export interface AppStorageStatus {
  path: string;
  used_bytes: number;
  used_gb: number;
  max_gb: number;
  usage_pct: number;
  warning: boolean;
  exceeded: boolean;
}

export interface YoutubeAuthStatus {
  configured: boolean;
  connected: boolean;
  channel_title: string | null;
  account_email: string | null;
  redirect_uri: string | null;
}

export interface SystemDiagnosticsInfo {
  version: string;
  os: string;
  arch: string;
  data_dir: string;
  logs_dir: string;
  ffmpeg_available: boolean;
  ffprobe_available: boolean;
  obs_encoder_hint?: string | null;
  obs_pipewire_hint?: string | null;
}

export interface EpisodeLiveProgress {
  episode_id: string;
  stage: string;
  percent: number;
  speed: string | null;
  fps: number | null;
  eta_secs: number | null;
  encoder: string | null;
  output_size_bytes: number;
  paused_by_user: boolean;
  paused_by_game: boolean;
  wait_remaining_secs: number | null;
  awaiting_confirmation: boolean;
  logs: string[];
}

export interface TestRecordingResult {
  ok: boolean;
  width: number;
  height: number;
  duration_secs: number;
  is_black_screen: boolean;
  has_audio_stream: boolean;
  max_volume_db: number | null;
  audio_silent: boolean;
  obs_audio_attached: boolean;
  summary: string;
  warnings: string[];
}

export interface RecoverableRecording {
  file_path: string;
  file_name: string;
  size_bytes: number;
  modified_at: string;
  suggested_game_id: number | null;
  suggested_game_name: string | null;
}

export interface LiveRecordingStatus {
  active: boolean;
  recording_enabled?: boolean;
  session_id: string | null;
  game_id: number | null;
  game_name: string | null;
  episode_number: number | null;
  trigger_mode: string | null;
  started_at: string | null;
  elapsed_secs: number;
  next_split_in_secs: number | null;
  current_file: string | null;
  split_supported: boolean;
  obs_connected: boolean;
  pending_start_in_secs?: number | null;
  pending_game_name?: string | null;
}

export interface HealthResponse {
  status: string;
  version: string;
  obs_connected: boolean;
  recording: LiveRecordingStatus;
  disk: DiskStatus;
  app_storage?: AppStorageStatus;
  wizard_completed: boolean;
}

export interface Game {
  id: number;
  name: string;
  slug: string;
  app_kind?: AppKind;
  executables: string[];
  match_cmdline: boolean;
  enabled: boolean;
  destination_override: DestinationMode | null;
  youtube_playlist_id: string | null;
  auto_playlist: boolean;
  next_episode_number: number;
  custom_ai_prompt: string | null;
  local_folder_name: string | null;
  editing_preset_override?: EditingPreset | null;
  thumbnail_style_override?: ThumbnailStyle | null;
  youtube_privacy_override?: YoutubePrivacy | null;
  start_delay_secs_override?: number | null;
  created_at: string;
  updated_at: string;
}

export interface GameInput {
  name: string;
  app_kind?: AppKind;
  executables: string[];
  match_cmdline: boolean;
  enabled: boolean;
  destination_override: DestinationMode | null;
  auto_playlist: boolean;
  next_episode_number: number;
  custom_ai_prompt: string | null;
  local_folder_name: string | null;
  editing_preset_override?: EditingPreset | null;
  thumbnail_style_override?: ThumbnailStyle | null;
  youtube_privacy_override?: YoutubePrivacy | null;
  start_delay_secs_override?: number | null;
}

export interface RunningProcessCandidate {
  pid: number;
  name: string;
  executable: string;
  cmdline_hint: string | null;
  is_proton_or_wine: boolean;
}

export interface Episode {
  id: string;
  session_id: string;
  game_id: number;
  game_name: string | null;
  episode_number: number;
  state: 'recording' | 'processing' | 'uploading' | 'done' | 'failed';
  substate: string | null;
  source_file_path: string;
  final_file_path: string | null;
  duration_secs: number;
  file_size_bytes: number;
  title: string | null;
  description: string | null;
  memory_summary: string | null;
  thumbnail_path: string | null;
  destination: DestinationMode;
  youtube_video_id: string | null;
  youtube_bytes_uploaded: number;
  local_file_deleted?: boolean;
  user_context?: string | null;
  is_short?: boolean;
  thumbnail_headline?: string | null;
  error_module: string | null;
  error_code: string | null;
  error_message: string | null;
  error_action: string | null;
  recorded_at: string;
  completed_at: string | null;
}

export interface LogEvent {
  id: number;
  timestamp: string;
  level: LogLevel;
  module: string;
  message: string;
  error_code: string | null;
  suggested_action: string | null;
  session_id: string | null;
  episode_id: string | null;
  fields_json: string | null;
}

export interface AiProviderUsageBreakdown {
  provider: string;
  model: string;
  requests_today: number;
  input_tokens: number;
  output_tokens: number;
  total_tokens: number;
  has_estimated: boolean;
  quota_errors_today: number;
}

export interface AiQuotaSummary {
  usage_date: string;
  active_provider: string;
  active_model: string;
  requests_today: number;
  input_tokens_today: number;
  output_tokens_today: number;
  total_tokens_today: number;
  total_tokens_all_time: number;
  has_estimated_tokens: boolean;
  daily_token_limit: number;
  daily_request_limit: number;
  quota_exhausted: boolean;
  quota_errors_today: number;
  last_quota_error: string | null;
  last_quota_error_at: string | null;
  by_provider: AiProviderUsageBreakdown[];
}

export interface DailyQuotaSummary {
  quota_date: string;
  units_used: number;
  daily_limit: number;
  uploads_today: number;
  remaining_units: number;
  ai?: AiQuotaSummary | null;
}

export interface EditingConfig {
  preset: EditingPreset;
  game_editing_preset?: EditingPreset | null;
  trim_silence_edges: boolean;
  cut_middle_pauses: boolean;
  cut_afk_freeze?: boolean;
  afk_min_secs?: number;
  use_hw_accel?: boolean;
  max_cpu_threads?: number;
  silence_noise_db: number;
  min_silence_secs: number;
  normalize_audio: boolean;
  denoise_audio: boolean;
  intro_path: string | null;
  outro_path: string | null;
  watermark_path: string | null;
  lower_third_enabled: boolean;
  lower_third_name: string;
  lower_third_role: string;
  lower_third_accent_hex: string;
  lower_third_duration_secs: number;
  subtitles_enabled?: boolean;
  auto_detect_shorts: boolean;
  short_max_duration_secs: number;
  short_require_vertical: boolean;
  short_auto_hashtag: boolean;
  short_editing_preset: EditingPreset | null;
  short_thumbnail_style: ThumbnailStyle | null;
  edit_system_prompt: string;
}

export interface ThumbnailConfig {
  style: ThumbnailStyle;
  enhance: boolean;
  accent_color: string;
  bg_color: string;
  text_color: string;
  badge_position: string;
  logo_path: string | null;
  editorial_sublabel: string;
  ai_image_model: string;
  thumbnail_system_prompt: string;
}

export type FolderLayout = 'app_root' | 'by_game' | 'by_game_date' | 'by_date';

export interface AppConfig {
  mode: AppMode;
  server: { host: string; port: number };
  obs: {
    host: string;
    port: number;
    auto_launch: boolean;
    auto_close: boolean;
    executable_path: string | null;
    launch_args: string[];
    respect_manual_recording: boolean;
    capture_scene: string | null;
    use_isolated_collection?: boolean;
    scene_collection_name?: string | null;
    auto_switch_scene: boolean;
    capture_mode: string;
    auto_fit_canvas: boolean;
    audio_mode: 'game_only' | 'desktop' | string;
    fallback_to_desktop_audio?: boolean;
    record_microphone: boolean;
    microphone_device: string | null;
  };
  rules: {
    recording_enabled?: boolean;
    split_interval_mins: number;
    short_tail_merge_mins: number;
    min_session_discard_secs: number;
    start_delay_secs?: number;
    post_record_edit_mode?: PostRecordEditMode;
    edit_start_delay_secs?: number;
    notify_on_edit_start?: boolean;
    focus_window_on_record_end?: boolean;
    pre_upload_health_check?: boolean;
    disk_guard_min_gb: number;
    max_app_storage_gb: number;
    max_app_storage_action: StorageLimitAction;
    retention_days_after_upload: number;
    inbox_dir: string | null;
    delete_local_after_upload: boolean;
    review_before_publish: boolean;
    watcher_poll_secs: number;
    watcher_exit_debounce_secs: number;
    smart_pause_on_game: boolean;
    smart_pause_fullscreen: boolean;
    smart_pause_cpu_threshold: number;
    upload_bandwidth_limit_mbps: number;
  };
  destination: {
    mode: DestinationMode;
    local_output_dir: string | null;
    folder_layout?: FolderLayout;
    youtube_daily_quota_limit: number;
    youtube_auto_playlist: boolean;
    youtube_privacy: YoutubePrivacy;
    local_filename_template: string;
  };
  ai: {
    provider: 'cli' | 'api';
    cli_preset: 'agy' | 'claude' | 'codex' | 'custom';
    cli_command: string;
    cli_timeout_secs: number;
    api_provider_preset: string;
    api_base_url: string;
    api_model: string;
    frame_count: number;
    memory_episodes_count: number;
    analyze_audio: boolean;
    thumbnail_enhance: boolean;
    thumbnail_badge: boolean;
    daily_token_limit?: number;
    daily_request_limit?: number;
    system_prompt: string;
  };
  editing: EditingConfig;
  thumbnail: ThumbnailConfig;
  notifications: {
    desktop_enabled: boolean;
    webhook_enabled: boolean;
    webhook_kind: string;
  };
  ui: {
    theme: ThemePreference;
    language: LanguagePreference;
    wizard_completed: boolean;
    minimize_to_tray: boolean;
    start_minimized: boolean;
    launch_at_login?: boolean;
    auto_exit_after_session?: boolean;
  };
}

export interface ObsConnectionInfo {
  obs_version: string;
  websocket_version: string;
  is_recording: boolean;
  split_supported: boolean;
  note: string | null;
}

export interface AudioDeviceInfo {
  id: string;
  label: string;
  is_default: boolean;
  is_obs_current?: boolean;
}

export interface ObsSceneSetupResult {
  scene_name: string;
  source_name: string;
  capture_kind: string;
  created_scene: boolean;
  created_source: boolean;
  canvas_fitted?: boolean;
  audio_configured?: boolean;
  note: string | null;
}

export interface AiTestResult {
  provider: string;
  model: string;
  latency_ms: number;
  reply_preview: string;
}

export interface SmartPauseStatus {
  paused: boolean;
  reason: string | null;
  cpu_percent: number;
  active_game: string | null;
}

export interface SaveSettingsSecrets {
  obsPassword?: string;
  aiApiKey?: string;
  webhookUrl?: string;
}
