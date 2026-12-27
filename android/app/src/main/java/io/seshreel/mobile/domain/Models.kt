package io.seshreel.mobile.domain

enum class YoutubePrivacy(val apiValue: String, val labelPt: String) {
    Private("private", "Privado (só você vê)"),
    Unlisted("unlisted", "Não listado (por link)");

    companion object {
        // Safety policy: never allow direct Public uploads; coerce unknown/public to Private.
        fun fromStorage(raw: String?): YoutubePrivacy = when (raw?.lowercase()) {
            "unlisted" -> Unlisted
            else -> Private
        }
    }
}

enum class EditingPreset(val storageKey: String, val labelPt: String, val descriptionPt: String) {
    None("none", "Nenhuma", "Mantém o vídeo exatamente como foi gravado."),
    Basic("basic", "Básica", "Remove pequena pausa inicial/final e normaliza em MP4."),
    Polished("polished", "Polida", "Corte limpo de bordas + acabamento suave."),
    AiDirected("ai_directed", "Guiada por IA", "A IA escolhe os melhores trechos para manter.");

    companion object {
        fun fromStorage(raw: String?): EditingPreset =
            entries.firstOrNull { it.storageKey == raw } ?: Basic
    }
}

enum class ThumbnailStyle(val storageKey: String, val labelPt: String, val descriptionPt: String) {
    Editorial("editorial", "Editorial", "Faixa sóbria institucional com título e cor do mandato."),
    Clean("clean", "Limpa", "Apenas o melhor frame do vídeo com leve melhoria."),
    Episode("episode", "Numerada #NN", "Frame limpo com selo discreto de episódio."),
    AiGenerated("ai_generated", "IA (Gemini)", "Capa criada pela IA com base no frame (com fallback Editorial).");

    companion object {
        fun fromStorage(raw: String?): ThumbnailStyle =
            entries.firstOrNull { it.storageKey == raw } ?: Editorial
    }
}

enum class ThemePreference(val storageKey: String, val labelPt: String) {
    System("system", "Sistema"),
    Dark("dark", "Escuro"),
    Light("light", "Claro");

    companion object {
        fun fromStorage(raw: String?): ThemePreference =
            entries.firstOrNull { it.storageKey == raw } ?: Dark
    }
}

enum class UploadProcessingMode(val storageKey: String, val labelPt: String, val hintPt: String) {
    Raw("raw", "Editar + IA", "Aplica edição, cria título e capa e sobe no YouTube"),
    Ready("ready", "Já pronto", "Pula a edição e envia direto para o YouTube"),
    EditOnly("edit_only", "Só editar", "Salva na galeria do celular, sem subir");

    companion object {
        fun fromStorage(raw: String?): UploadProcessingMode =
            entries.firstOrNull { it.storageKey == raw } ?: Raw
    }
}

enum class VideoFormatOverride(val storageKey: String, val labelPt: String) {
    Auto("auto", "Automático"),
    Short("short", "Curto (Shorts)"),
    Long("long", "Longo");

    companion object {
        fun fromStorage(raw: String?): VideoFormatOverride =
            entries.firstOrNull { it.storageKey == raw } ?: Auto
    }
}

enum class EpisodeState(val storageKey: String, val labelPt: String) {
    Queued("queued", "Na fila"),
    Processing("processing", "Processando"),
    Paused("paused", "Pausado"),
    AwaitingReview("awaiting_review", "Revisão"),
    Uploading("uploading", "Enviando"),
    Done("done", "Concluído"),
    Failed("failed", "Falhou");

    companion object {
        fun fromStorage(raw: String?): EpisodeState =
            entries.firstOrNull { it.storageKey == raw } ?: Queued
    }
}

enum class LogLevel(val storageKey: String, val labelPt: String) {
    Info("info", "Info"),
    Warn("warn", "Aviso"),
    Error("error", "Erro");

    companion object {
        fun fromStorage(raw: String?): LogLevel =
            entries.firstOrNull { it.storageKey == raw } ?: Info
    }
}

data class AppConfig(
    val wizardCompleted: Boolean = false,
    val theme: ThemePreference = ThemePreference.Dark,
    val youtubePrivacy: YoutubePrivacy = YoutubePrivacy.Private,
    val youtubeDailyQuotaLimit: Int = 8400,
    val youtubeAutoPlaylist: Boolean = true,
    val geminiModel: String = "gemini-2.5-flash",
    val geminiImageModel: String = "gemini-2.5-flash-image",
    val frameCount: Int = 8,
    val editingPreset: EditingPreset = EditingPreset.Basic,
    val trimEdgeSecs: Float = 0.6f,
    val autoDetectShorts: Boolean = true,
    val shortMaxDurationSecs: Int = 180,
    val shortRequireVertical: Boolean = true,
    val shortAutoHashtag: Boolean = true,
    val thumbnailStyle: ThumbnailStyle = ThumbnailStyle.Editorial,
    val accentColorHex: String = "#1E3A8A",
    val editorialSublabel: String = "PRESTAÇÃO DE CONTAS",
    val reviewBeforePublish: Boolean = false,
    val metadataPrompt: String = DefaultPrompts.METADATA_PROMPT,
    val editPrompt: String = DefaultPrompts.EDIT_PROMPT,
    val thumbnailPrompt: String = DefaultPrompts.THUMBNAIL_PROMPT
)

data class Project(
    val id: Long,
    val name: String,
    val youtubePlaylistId: String? = null,
    val autoPlaylist: Boolean = true,
    val nextEpisodeNumber: Int = 1,
    val customAiPrompt: String? = null,
    val editingPresetOverride: EditingPreset? = null,
    val thumbnailStyleOverride: ThumbnailStyle? = null,
    val privacyOverride: YoutubePrivacy? = null,
    val createdAt: Long = System.currentTimeMillis()
)

data class Episode(
    val id: String,
    val projectId: Long,
    val projectName: String,
    val episodeNumber: Int,
    val state: EpisodeState,
    val stepLabel: String,
    val uploadMode: UploadProcessingMode,
    val sourcePath: String,
    val outputPath: String? = null,
    val thumbnailPath: String? = null,
    val durationSecs: Int = 0,
    val fileSizeBytes: Long = 0,
    val bytesUploaded: Long = 0,
    val isShort: Boolean = false,
    val useAi: Boolean = true,
    val title: String? = null,
    val description: String? = null,
    val userContext: String? = null,
    val thumbnailHeadline: String? = null,
    val youtubeVideoId: String? = null,
    val privacy: YoutubePrivacy = YoutubePrivacy.Private,
    val gallerySavedUri: String? = null,
    val errorMessage: String? = null,
    val errorAction: String? = null,
    val createdAt: Long = System.currentTimeMillis(),
    val updatedAt: Long = System.currentTimeMillis()
)

data class UploadOptions(
    val projectId: Long? = null,
    val uploadMode: UploadProcessingMode = UploadProcessingMode.Raw,
    val videoFormat: VideoFormatOverride = VideoFormatOverride.Auto,
    val userContext: String = "",
    val customTitle: String = "",
    val useAi: Boolean = true,
    val skipThumbnail: Boolean = false,
    val customThumbnailUri: String? = null,
    val privacyOverride: YoutubePrivacy? = null,
    val reviewBeforePublish: Boolean? = null
)

data class QuotaEntry(
    val id: Long,
    val quotaDate: String,
    val episodeId: String?,
    val operation: String,
    val units: Int,
    val createdAt: Long
)

data class AiUsageMetrics(
    val inputTokens: Long = 0L,
    val outputTokens: Long = 0L,
    val totalTokens: Long = 0L
)

data class AiQuotaSummary(
    val date: String,
    val activeModel: String,
    val requestsToday: Int,
    val inputTokensToday: Long,
    val outputTokensToday: Long,
    val totalTokensToday: Long,
    val totalTokensAllTime: Long,
    val quotaExhausted: Boolean,
    val quotaErrorsToday: Int,
    val lastQuotaError: String? = null
)

data class QuotaSummary(
    val date: String,
    val usedUnits: Int,
    val dailyLimit: Int,
    val entries: List<QuotaEntry>,
    val ai: AiQuotaSummary? = null
)

data class LogEvent(
    val id: Long,
    val level: LogLevel,
    val module: String,
    val message: String,
    val errorCode: String? = null,
    val suggestedAction: String? = null,
    val timestamp: Long
)

data class YoutubeAuthStatus(
    val configured: Boolean = false,
    val connected: Boolean = false,
    val channelTitle: String? = null
)

data class AiChapter(val timestamp: String, val title: String)

data class AiMetadata(
    val title: String,
    val description: String,
    val chapters: List<AiChapter> = emptyList(),
    val tags: List<String> = emptyList(),
    val thumbnailFrameIndex: Int = 0,
    val thumbnailHeadline: String = ""
)

data class AiEditSegment(
    val startSecs: Double,
    val endSecs: Double,
    val reason: String = ""
)

data class AiEditPlan(
    val keepSegments: List<AiEditSegment> = emptyList(),
    val notes: String = "",
    val skipRecommended: Boolean = false,
    val skipReason: String? = null
)
