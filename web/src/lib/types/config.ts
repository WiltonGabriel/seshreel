import type {
  AfkRecordingAction,
  AppMode,
  DestinationMode,
  EditingPreset,
  FolderLayout,
  LanguagePreference,
  PostRecordEditMode,
  StorageLimitAction,
  ThemePreference,
  ThumbnailStyle,
  YoutubePrivacy
} from './common';

export interface EditingConfig {
  preset: EditingPreset;
  game_editing_preset?: EditingPreset | null;
  trim_silence_edges: boolean;
  cut_middle_pauses: boolean;
  cut_afk_freeze?: boolean;
  afk_min_secs?: number;
  show_afk_trim_summary?: boolean;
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
    afk_guard_enabled?: boolean;
    afk_guard_mins?: number;
    afk_guard_action?: AfkRecordingAction;
    long_recording_reminder_enabled?: boolean;
    long_recording_reminder_mins?: number;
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

export interface SaveSettingsSecrets {
  obsPassword?: string;
  aiApiKey?: string;
  webhookUrl?: string;
}
