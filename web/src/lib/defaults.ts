import type { ResolvedLang } from './i18n';
import type { AppConfig } from './types';

export const DEFAULT_SYSTEM_PROMPT_PT = `Você gera metadados de arquivo para gravações de gameplay e sessões de aplicativos em português do Brasil.
Tom: direto ao ponto, descritivo e neutro. Sem clickbait, sem exclamações, sem emojis, sem marketing e sem pedidos de like/inscrição.
Use a memória dos episódios anteriores apenas para dar continuidade natural ao ponto em que o jogador parou.
Escolha como thumbnail_frame_index o índice de um frame nítido de gameplay/uso real, evitando menus, telas pretas ou loading.

Responda EXCLUSIVAMENTE com um objeto JSON válido contendo:
- "title": "<Jogo/App> #<NN> — <resumo curto da região/etapa até onde parou>"
- "description": descrição objetiva em 1 parágrafo curto + lista de capítulos
- "chapters": lista de objetos {"timestamp": "MM:SS", "title": "..."} baseados nos timestamps dos frames
- "tags": lista curta de 4 a 8 tags factuais
- "memory_summary": 1 única linha factual dizendo o que foi feito e onde parou
- "thumbnail_frame_index": inteiro (0 até total_frames - 1)
- "thumbnail_headline": chamada curta opcional de 2 a 4 palavras em caixa alta (ou string vazia)`;

export const DEFAULT_SYSTEM_PROMPT_EN = `You generate archival metadata for gameplay recordings and app sessions in English.
Tone: direct, factual, and neutral. No clickbait, no exclamation marks, no emojis, no marketing, and no like/subscribe calls.
Use the memory from previous episodes only to continue naturally from where the player left off.
Pick as thumbnail_frame_index a crisp real gameplay/usage frame, avoiding menus, black screens, or loading screens.

Reply EXCLUSIVELY with a valid JSON object containing:
- "title": "<Game/App> #<NN> — <short summary of region/stage reached>"
- "description": concise 1-paragraph factual description + chapters list
- "chapters": list of {"timestamp": "MM:SS", "title": "..."} based on frame timestamps
- "tags": short list of 4 to 8 factual tags
- "memory_summary": 1 single factual line stating what was done and where the session stopped
- "thumbnail_frame_index": integer (0 to total_frames - 1)
- "thumbnail_headline": optional short 2-4 word uppercase headline (or empty string)`;

export const DEFAULT_CREATOR_SYSTEM_PROMPT_PT = `Você gera metadados profissionais e jornalísticos para vídeos institucionais, prestação de contas e conteúdo de criadores em português do Brasil.
Tom: claro, sério, objetivo e respeitoso. Sem clickbait, sem exclamações exageradas e sem gírias.
Quando houver áudio anexado, use a fala para identificar exatamente o assunto, local/bairro, obra, projeto ou pauta abordada.
Se o vídeo for marcado como curto (Short/TikTok), crie um título direto e descrição enxuta sem capítulos longos.
Escolha em thumbnail_frame_index um frame nítido, bem iluminado e com o rosto/assunto em destaque.

Responda EXCLUSIVAMENTE com um objeto JSON válido contendo:
- "title": título informativo e direto (máx. 85 caracteres)
- "description": resumo objetivo em 1-2 parágrafos + pontos principais
- "chapters": lista de objetos {"timestamp": "MM:SS", "title": "..."} (vazia para vídeos curtos)
- "tags": lista de 5 a 10 tags relevantes ao tema e localidade
- "memory_summary": 1 única linha factual resumindo o tema do vídeo
- "thumbnail_frame_index": inteiro (0 até total_frames - 1)
- "thumbnail_headline": chamada curta e forte de 2 a 4 palavras em caixa alta para a capa`;

export const DEFAULT_CREATOR_SYSTEM_PROMPT_EN = `You generate professional, journalistic metadata for institutional updates and creator videos in English.
Tone: clear, serious, objective, and respectful. No clickbait, no hype, and no slang.
When audio is attached, use the speech to identify the exact topic, location, project, or agenda item.
If the video is flagged as a Short/TikTok, keep the title punchy and the description concise with no long chapters.
Pick thumbnail_frame_index showing a sharp, well-lit frame with the speaker or main subject clearly visible.

Reply EXCLUSIVELY with a valid JSON object containing:
- "title": informative, direct title (max 85 chars)
- "description": concise 1-2 paragraph summary + key points
- "chapters": list of {"timestamp": "MM:SS", "title": "..."} (empty for short videos)
- "tags": 5 to 10 relevant topic tags
- "memory_summary": 1 single factual line summarizing the video topic
- "thumbnail_frame_index": integer (0 to total_frames - 1)
- "thumbnail_headline": short, strong 2-4 word uppercase headline for the thumbnail`;

export const DEFAULT_EDIT_SYSTEM_PROMPT_PT = `Você é um editor de vídeo objetivo e com liberdade editorial. Receberá a duração total, silêncios detectados, trechos de tela parada/loading/AFK detectados, frames de prévia com timestamps e, quando disponível, áudio/contexto.
Sua tarefa é montar a lista de trechos a MANTER (keep_segments), removendo telas de loading, menus parados, momentos AFK, começos mortos, finais após encerramento e pausas longas desnecessárias, sem cortar frases no meio nem ação real.
Preserve transições naturais com pequena margem de respiro.
Se o vídeo inteiro for apenas tela de loading, tela parada ou sem conteúdo útil para publicar, defina skip_recommended como true e explique em skip_reason.

Responda EXCLUSIVAMENTE com um objeto JSON válido:
- "keep_segments": [{"start_secs": 0.0, "end_secs": 12.5, "reason": "gameplay ou fala principal"}]
- "lower_third_title": título curto opcional para tarja inferior (ou null)
- "lower_third_subtitle": subtítulo curto opcional para tarja inferior (ou null)
- "notes": resumo curto das decisões de corte (ou null)
- "skip_recommended": true ou false
- "skip_reason": motivo curto caso skip_recommended seja true (ou null)`;

export const DEFAULT_EDIT_SYSTEM_PROMPT_EN = `You are a concise video editor with full editorial freedom. You will receive total duration, detected silence intervals, detected static/loading/AFK intervals, preview frames with timestamps, and optional audio/context.
Build a list of segments to KEEP (keep_segments), removing loading screens, idle menus, AFK stretches, dead intros, trailing wrap-ups, and overly long pauses without cutting mid-sentence or real action.
Preserve natural pacing with short breathing margins.
If the entire video is just a loading screen, static screen, or has no useful content to publish, set skip_recommended to true and explain in skip_reason.

Reply EXCLUSIVELY with a valid JSON object:
- "keep_segments": [{"start_secs": 0.0, "end_secs": 12.5, "reason": "main gameplay or speech"}]
- "lower_third_title": optional short lower-third title (or null)
- "lower_third_subtitle": optional short lower-third subtitle (or null)
- "notes": brief summary of edit choices (or null)
- "skip_recommended": true or false
- "skip_reason": short reason when skip_recommended is true (or null)`;

export const DEFAULT_THUMBNAIL_SYSTEM_PROMPT_PT = `Crie uma capa profissional em formato 16:9 para YouTube baseada no frame de referência anexado.
Mantenha a fisionomia e a cena real com aparência sóbria, jornalística e institucional.
Use iluminação limpa, leve contraste profissional, fundo levemente escurecido atrás do texto e tipografia sem serifa bem legível.
Cor de destaque: {accent_color}. Título principal: "{headline}". Contexto: "{title}".
Sem emojis, sem exageros, sem bordas neon e sem aparência de thumbnail de jogo.`;

export const DEFAULT_THUMBNAIL_SYSTEM_PROMPT_EN = `Create a professional 16:9 YouTube thumbnail based on the attached reference frame.
Keep the person and real scene looking clean, serious, journalistic, and trustworthy.
Use balanced lighting, subtle contrast, a gentle dark scrim behind text, and crisp sans-serif typography.
Accent color: {accent_color}. Main headline: "{headline}". Context: "{title}".
No emojis, no neon borders, no clickbait clutter, and no gaming aesthetic.`;

export const DEFAULT_SYSTEM_PROMPT = DEFAULT_SYSTEM_PROMPT_PT;

export const SERIOUS_PALETTES = [
  { name: 'Marinho', accent: '#1E3A8A', bg: '#0F172A', text: '#F8FAFC' },
  { name: 'Grafite', accent: '#475569', bg: '#0F172A', text: '#F8FAFC' },
  { name: 'Esmeralda', accent: '#065F46', bg: '#052E16', text: '#F8FAFC' },
  { name: 'Bordô', accent: '#7F1D1D', bg: '#1C1917', text: '#FAF7F5' },
  { name: 'Âmbar', accent: '#B45309', bg: '#1C1917', text: '#FAF7F5' },
  { name: 'Azul', accent: '#0369A1', bg: '#082F49', text: '#F8FAFC' }
];

export function defaultSystemPromptFor(lang: ResolvedLang): string {
  return lang === 'en' ? DEFAULT_SYSTEM_PROMPT_EN : DEFAULT_SYSTEM_PROMPT_PT;
}

export function defaultCreatorPromptFor(lang: ResolvedLang): string {
  return lang === 'en' ? DEFAULT_CREATOR_SYSTEM_PROMPT_EN : DEFAULT_CREATOR_SYSTEM_PROMPT_PT;
}

export function defaultEditPromptFor(lang: ResolvedLang): string {
  return lang === 'en' ? DEFAULT_EDIT_SYSTEM_PROMPT_EN : DEFAULT_EDIT_SYSTEM_PROMPT_PT;
}

export function defaultThumbnailPromptFor(lang: ResolvedLang): string {
  return lang === 'en' ? DEFAULT_THUMBNAIL_SYSTEM_PROMPT_EN : DEFAULT_THUMBNAIL_SYSTEM_PROMPT_PT;
}

export function isDefaultSystemPrompt(text: string): boolean {
  const trimmed = (text ?? '').trim();
  return (
    trimmed.length === 0 ||
    trimmed === DEFAULT_SYSTEM_PROMPT_PT.trim() ||
    trimmed === DEFAULT_SYSTEM_PROMPT_EN.trim()
  );
}

export const DEFAULT_CONFIG: AppConfig = {
  mode: 'obs',
  server: { host: '127.0.0.1', port: 48765 },
  obs: {
    host: '127.0.0.1',
    port: 4455,
    auto_launch: true,
    auto_close: true,
    executable_path: null,
    launch_args: ['--minimize-to-tray'],
    respect_manual_recording: true,
    capture_scene: 'SeshReel',
    use_isolated_collection: true,
    scene_collection_name: 'SeshReel',
    auto_switch_scene: true,
    capture_mode: 'auto',
    auto_fit_canvas: true,
    audio_mode: 'game_only',
    fallback_to_desktop_audio: false,
    record_microphone: false,
    microphone_device: null
  },
  rules: {
    recording_enabled: true,
    split_interval_mins: 60,
    short_tail_merge_mins: 15,
    min_session_discard_secs: 120,
    start_delay_secs: 10,
    post_record_edit_mode: 'auto_delay',
    edit_start_delay_secs: 15,
    notify_on_edit_start: true,
    focus_window_on_record_end: false,
    pre_upload_health_check: true,
    afk_guard_enabled: true,
    afk_guard_mins: 15,
    afk_guard_action: 'notify',
    long_recording_reminder_enabled: true,
    long_recording_reminder_mins: 90,
    disk_guard_min_gb: 15,
    max_app_storage_gb: 100,
    max_app_storage_action: 'cleanup_uploaded',
    retention_days_after_upload: 14,
    inbox_dir: null,
    delete_local_after_upload: false,
    review_before_publish: false,
    watcher_poll_secs: 2,
    watcher_exit_debounce_secs: 5,
    smart_pause_on_game: true,
    smart_pause_fullscreen: true,
    smart_pause_cpu_threshold: 85,
    upload_bandwidth_limit_mbps: 0
  },
  destination: {
    mode: 'local',
    local_output_dir: null,
    folder_layout: 'app_root',
    youtube_daily_quota_limit: 8400,
    youtube_auto_playlist: true,
    youtube_privacy: 'private',
    local_filename_template: '{ep:02} - {title}'
  },
  ai: {
    provider: 'cli',
    cli_preset: 'agy',
    cli_command: 'agy -p',
    cli_timeout_secs: 90,
    api_provider_preset: 'gemini',
    api_base_url: 'https://generativelanguage.googleapis.com',
    api_model: 'gemini-2.5-flash',
    frame_count: 12,
    memory_episodes_count: 5,
    analyze_audio: false,
    thumbnail_enhance: true,
    thumbnail_badge: false,
    daily_token_limit: 0,
    daily_request_limit: 0,
    system_prompt: DEFAULT_SYSTEM_PROMPT_PT
  },
  editing: {
    preset: 'basic',
    game_editing_preset: null,
    trim_silence_edges: false,
    cut_middle_pauses: false,
    cut_afk_freeze: true,
    afk_min_secs: 60,
    show_afk_trim_summary: true,
    use_hw_accel: true,
    max_cpu_threads: 0,
    silence_noise_db: -35,
    min_silence_secs: 1.2,
    normalize_audio: false,
    denoise_audio: false,
    intro_path: null,
    outro_path: null,
    watermark_path: null,
    lower_third_enabled: false,
    lower_third_name: '',
    lower_third_role: '',
    lower_third_accent_hex: '#1E3A8A',
    lower_third_duration_secs: 6,
    subtitles_enabled: false,
    auto_detect_shorts: true,
    short_max_duration_secs: 180,
    short_require_vertical: true,
    short_auto_hashtag: true,
    short_editing_preset: null,
    short_thumbnail_style: null,
    edit_system_prompt: DEFAULT_EDIT_SYSTEM_PROMPT_PT
  },
  thumbnail: {
    style: 'clean',
    enhance: true,
    accent_color: '#1E3A8A',
    bg_color: '#0F172A',
    text_color: '#F8FAFC',
    badge_position: 'bottom_right',
    logo_path: null,
    editorial_sublabel: '',
    ai_image_model: 'gemini-2.5-flash-image',
    thumbnail_system_prompt: DEFAULT_THUMBNAIL_SYSTEM_PROMPT_PT
  },
  notifications: {
    desktop_enabled: true,
    webhook_enabled: false,
    webhook_kind: 'discord'
  },
  ui: {
    theme: 'system',
    language: 'auto',
    wizard_completed: false,
    minimize_to_tray: true,
    start_minimized: false,
    launch_at_login: true,
    auto_exit_after_session: false
  }
};

/** Safe deep clone for Svelte 5 reactive `$state` proxies, merging defaults for older persisted configs. */
export function cloneConfig(cfg: Partial<AppConfig>): AppConfig {
  const merged = JSON.parse(JSON.stringify(cfg ?? {})) as Partial<AppConfig>;
  return {
    ...DEFAULT_CONFIG,
    ...merged,
    server: { ...DEFAULT_CONFIG.server, ...(merged.server ?? {}) },
    obs: { ...DEFAULT_CONFIG.obs, ...(merged.obs ?? {}) },
    rules: { ...DEFAULT_CONFIG.rules, ...(merged.rules ?? {}) },
    destination: { ...DEFAULT_CONFIG.destination, ...(merged.destination ?? {}) },
    ai: { ...DEFAULT_CONFIG.ai, ...(merged.ai ?? {}) },
    editing: { ...DEFAULT_CONFIG.editing, ...(merged.editing ?? {}) },
    thumbnail: { ...DEFAULT_CONFIG.thumbnail, ...(merged.thumbnail ?? {}) },
    notifications: { ...DEFAULT_CONFIG.notifications, ...(merged.notifications ?? {}) },
    ui: { ...DEFAULT_CONFIG.ui, ...(merged.ui ?? {}) }
  };
}
