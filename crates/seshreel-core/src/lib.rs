pub mod config;
pub mod domain;
pub mod error;
pub mod paths;
pub mod prompts;
pub mod slug;
pub mod traits;

pub use config::{
    AfkRecordingAction, AiConfig, AiProviderKind, AppConfig, AppMode, CliPreset,
    DEFAULT_CREATOR_SYSTEM_PROMPT_EN, DEFAULT_CREATOR_SYSTEM_PROMPT_PT,
    DEFAULT_EDIT_SYSTEM_PROMPT_EN, DEFAULT_EDIT_SYSTEM_PROMPT_PT, DEFAULT_SYSTEM_PROMPT,
    DEFAULT_SYSTEM_PROMPT_EN, DEFAULT_THUMBNAIL_SYSTEM_PROMPT_EN,
    DEFAULT_THUMBNAIL_SYSTEM_PROMPT_PT, DestinationConfig, DestinationMode, EditingConfig,
    EditingPreset, FolderLayout, LanguagePreference, NotificationConfig, ObsConfig,
    PostRecordEditMode, RecordingRulesConfig, SanitizedConfig, ServerConfig, StorageLimitAction,
    ThemePreference, ThumbnailConfig, ThumbnailStyle, UiConfig, VideoFormatOverride,
    YoutubePrivacy,
};
pub use domain::{
    AiProviderUsageBreakdown, AiQuotaSummary, AppKind, AppStorageStatus, DailyQuotaSummary,
    DiskStatus, Episode, EpisodeLiveProgress, EpisodeMemory, EpisodeProcessingOverrides,
    EpisodeState, FinalizingStatus, Game, GameInput, ImportVideoOptions, LiveRecordingStatus,
    LogEvent, LogFilter, LogLevel, RecoverableRecording, RunningProcessCandidate, Segment,
    SegmentStatus, Session, SessionState, SystemDiagnosticsInfo, TestRecordingResult, TriggerMode,
    UploadProcessingMode, YoutubeAuthStatus,
};
pub use error::{AppError, ErrorModule, ErrorPayload};
pub use paths::{AppPaths, default_videos_output_dir};
pub use slug::slugify;
pub use traits::{
    AiChapter, AiEditPlan, AiEditPlanRequest, AiEditSegment, AiGenerateRequest,
    AiGenerateResponse, AiProvider, AiTestResult, AiUsageMetrics, AudioDeviceInfo,
    EpisodeDestination, ObsConnectionInfo, ObsController, ObsEvent, ObsSceneSetupResult,
    SecretStore,
};
