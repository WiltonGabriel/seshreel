import type { AppKind, DestinationMode, EditingPreset, ThumbnailStyle, YoutubePrivacy } from './common';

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
