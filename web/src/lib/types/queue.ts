import type { DestinationMode, EditingPreset, LogLevel, UploadProcessingMode, YoutubePrivacy } from './common';

export interface FinalizingStatus {
  session_id: string;
  game_id: number;
  game_name: string;
  stage: string;
  detail: string;
  segment_count: number;
  percent?: number | null;
  speed?: string | null;
  output_size_bytes: number;
  total_source_bytes: number;
  started_at: string;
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

export interface RecoverableRecording {
  file_path: string;
  file_name: string;
  size_bytes: number;
  modified_at: string;
  suggested_game_id: number | null;
  suggested_game_name: string | null;
  duration_secs?: number | null;
  merge_group_id?: string | null;
  merge_reason?: string | null;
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
  finalizing?: FinalizingStatus | null;
}

export interface EpisodeProcessingOverrides {
  upload_mode?: UploadProcessingMode;
  use_ai?: boolean;
  custom_title?: string | null;
  custom_thumbnail_path?: string | null;
  skip_thumbnail?: boolean;
  privacy_override?: YoutubePrivacy | null;
  review_before_publish?: boolean | null;
  editing_preset_override?: EditingPreset | null;
  merged_parts_count?: number | null;
  afk_cuts_count?: number | null;
  afk_removed_secs?: number | null;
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
  processing_overrides?: EpisodeProcessingOverrides | null;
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

export interface SmartPauseStatus {
  paused: boolean;
  reason: string | null;
  cpu_percent: number;
  active_game: string | null;
}
