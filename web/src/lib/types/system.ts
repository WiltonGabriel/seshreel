import type { LiveRecordingStatus } from './queue';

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

export interface HealthResponse {
  status: string;
  version: string;
  obs_connected: boolean;
  recording: LiveRecordingStatus;
  disk: DiskStatus;
  app_storage?: AppStorageStatus;
  wizard_completed: boolean;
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
