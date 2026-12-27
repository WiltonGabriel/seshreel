package io.seshreel.mobile.data

import io.seshreel.mobile.data.repo.EpisodesRepository
import io.seshreel.mobile.data.repo.LogsRepository
import io.seshreel.mobile.data.repo.ProjectsRepository
import io.seshreel.mobile.data.repo.QuotaRepository
import io.seshreel.mobile.data.repo.SettingsRepository
import io.seshreel.mobile.domain.AppConfig
import io.seshreel.mobile.domain.EditingPreset
import io.seshreel.mobile.domain.Episode
import io.seshreel.mobile.domain.LogEvent
import io.seshreel.mobile.domain.LogLevel
import io.seshreel.mobile.domain.Project
import io.seshreel.mobile.domain.QuotaSummary
import io.seshreel.mobile.domain.ThumbnailStyle
import io.seshreel.mobile.domain.YoutubePrivacy
import kotlinx.coroutines.flow.StateFlow

/**
 * Facade aggregating single-responsibility SQLite repositories so UI/pipeline
 * code can share one instance without breaking existing callers.
 */
class AppRepositories(db: LocalDb, vault: SecretVault) {
    private val settingsRepo: SettingsRepository = SettingsRepository(db) { quotaRepo.refreshQuota() }
    private val projectsRepo: ProjectsRepository = ProjectsRepository(db)
    private val episodesRepo: EpisodesRepository = EpisodesRepository(db)
    private val quotaRepo: QuotaRepository = QuotaRepository(
        db = db,
        dailyLimitProvider = { settingsRepo.config.value.youtubeDailyQuotaLimit },
        activeModelProvider = { settingsRepo.config.value.geminiModel }
    )
    private val logsRepo: LogsRepository = LogsRepository(db, vault)

    val config: StateFlow<AppConfig> = settingsRepo.config
    val projects: StateFlow<List<Project>> = projectsRepo.projects
    val episodes: StateFlow<List<Episode>> = episodesRepo.episodes
    val logs: StateFlow<List<LogEvent>> = logsRepo.logs
    val quota: StateFlow<QuotaSummary> = quotaRepo.quota

    // Settings
    fun saveConfig(next: AppConfig) = settingsRepo.saveConfig(next)

    // Projects
    fun refreshProjects() = projectsRepo.refreshProjects()
    fun getOrCreateDefaultProject(): Project = projectsRepo.getOrCreateDefaultProject()
    fun getProject(id: Long): Project? = projectsRepo.getProject(id)
    fun createProject(
        name: String,
        autoPlaylist: Boolean = true,
        customAiPrompt: String? = null,
        editingPresetOverride: EditingPreset? = null,
        thumbnailStyleOverride: ThumbnailStyle? = null,
        privacyOverride: YoutubePrivacy? = null
    ): Long = projectsRepo.createProject(
        name = name,
        autoPlaylist = autoPlaylist,
        customAiPrompt = customAiPrompt,
        editingPresetOverride = editingPresetOverride,
        thumbnailStyleOverride = thumbnailStyleOverride,
        privacyOverride = privacyOverride
    )
    fun updateProject(project: Project) = projectsRepo.updateProject(project)
    fun deleteProject(id: Long) = projectsRepo.deleteProject(id)
    fun incrementEpisodeNumber(projectId: Long): Int = projectsRepo.incrementEpisodeNumber(projectId)
    fun setProjectPlaylistId(projectId: Long, playlistId: String) =
        projectsRepo.setProjectPlaylistId(projectId, playlistId)

    // Episodes
    fun refreshEpisodes() = episodesRepo.refreshEpisodes()
    fun getEpisode(id: String): Episode? = episodesRepo.getEpisode(id)
    fun upsertEpisode(ep: Episode) = episodesRepo.upsertEpisode(ep)
    fun deleteEpisode(id: String) = episodesRepo.deleteEpisode(id)
    fun recoverStaleEpisodes() = episodesRepo.recoverStaleEpisodes()

    // Quota
    fun recordQuota(episodeId: String?, operation: String, units: Int) =
        quotaRepo.recordQuota(episodeId, operation, units)
    fun recordAiUsage(
        episodeId: String?,
        model: String,
        operation: String,
        inputTokens: Long,
        outputTokens: Long,
        totalTokens: Long,
        status: String = "ok",
        errorMessage: String? = null
    ) = quotaRepo.recordAiUsage(
        episodeId,
        model,
        operation,
        inputTokens,
        outputTokens,
        totalTokens,
        status,
        errorMessage
    )
    fun refreshQuota() = quotaRepo.refreshQuota()

    // Logs & diagnostics
    fun log(
        level: LogLevel,
        module: String,
        message: String,
        errorCode: String? = null,
        suggestedAction: String? = null
    ) = logsRepo.log(level, module, message, errorCode, suggestedAction)
    fun clearLogs() = logsRepo.clearLogs()
    fun exportDiagnosticsText(): String = logsRepo.exportDiagnosticsText(settingsRepo.config.value)

    companion object {
        fun todayPtDate(): String = QuotaRepository.todayPtDate()
    }
}
