package io.seshreel.mobile

import android.app.Application
import io.seshreel.mobile.data.AppRepositories
import io.seshreel.mobile.data.LocalDb
import io.seshreel.mobile.data.SecretVault
import io.seshreel.mobile.pipeline.VideoPipeline

/**
 * Application-scoped dependency container so pipeline execution, DB connections,
 * and shared upload state survive Activity recreation (rotation, theme changes, etc.).
 */
class SeshReelApp : Application() {
    lateinit var vault: SecretVault
        private set
    lateinit var db: LocalDb
        private set
    lateinit var repos: AppRepositories
        private set
    lateinit var pipeline: VideoPipeline
        private set

    override fun onCreate() {
        super.onCreate()
        vault = SecretVault(applicationContext)
        db = LocalDb(applicationContext)
        repos = AppRepositories(db, vault)
        repos.recoverStaleEpisodes()
        pipeline = VideoPipeline(applicationContext, repos, vault)
    }
}
