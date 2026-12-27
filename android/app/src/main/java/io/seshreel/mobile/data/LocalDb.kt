package io.seshreel.mobile.data

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper

class LocalDb(context: Context) : SQLiteOpenHelper(context, DB_NAME, null, DB_VERSION) {

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            )
            """.trimIndent()
        )
        db.execSQL(
            """
            CREATE TABLE projects (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                youtube_playlist_id TEXT,
                auto_playlist INTEGER NOT NULL DEFAULT 1,
                next_episode_number INTEGER NOT NULL DEFAULT 1,
                custom_ai_prompt TEXT,
                editing_preset_override TEXT,
                thumbnail_style_override TEXT,
                privacy_override TEXT,
                created_at INTEGER NOT NULL
            )
            """.trimIndent()
        )
        db.execSQL(
            """
            CREATE TABLE episodes (
                id TEXT PRIMARY KEY,
                project_id INTEGER NOT NULL,
                project_name TEXT NOT NULL,
                episode_number INTEGER NOT NULL,
                state TEXT NOT NULL,
                step_label TEXT NOT NULL,
                upload_mode TEXT NOT NULL,
                source_path TEXT NOT NULL,
                output_path TEXT,
                thumbnail_path TEXT,
                duration_secs INTEGER NOT NULL DEFAULT 0,
                file_size_bytes INTEGER NOT NULL DEFAULT 0,
                bytes_uploaded INTEGER NOT NULL DEFAULT 0,
                is_short INTEGER NOT NULL DEFAULT 0,
                use_ai INTEGER NOT NULL DEFAULT 1,
                title TEXT,
                description TEXT,
                user_context TEXT,
                thumbnail_headline TEXT,
                youtube_video_id TEXT,
                privacy TEXT NOT NULL DEFAULT 'private',
                gallery_saved_uri TEXT,
                error_message TEXT,
                error_action TEXT,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            )
            """.trimIndent()
        )
        db.execSQL(
            """
            CREATE TABLE quota_ledger (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                quota_date TEXT NOT NULL,
                episode_id TEXT,
                operation TEXT NOT NULL,
                units INTEGER NOT NULL,
                created_at INTEGER NOT NULL
            )
            """.trimIndent()
        )
        db.execSQL(
            """
            CREATE TABLE event_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                level TEXT NOT NULL,
                module TEXT NOT NULL,
                message TEXT NOT NULL,
                error_code TEXT,
                suggested_action TEXT,
                timestamp INTEGER NOT NULL
            )
            """.trimIndent()
        )
        createAiUsageTable(db)

        // Default project so the creator can send videos right away without setup friction.
        val values = ContentValues().apply {
            put("name", "Publicações")
            put("auto_playlist", 1)
            put("next_episode_number", 1)
            put("created_at", System.currentTimeMillis())
        }
        db.insert("projects", null, values)
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) {
        if (oldVersion < 2) {
            createAiUsageTable(db)
        }
    }

    private fun createAiUsageTable(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS ai_usage_ledger (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                usage_date TEXT NOT NULL,
                model TEXT NOT NULL,
                operation TEXT NOT NULL,
                episode_id TEXT,
                input_tokens INTEGER NOT NULL DEFAULT 0,
                output_tokens INTEGER NOT NULL DEFAULT 0,
                total_tokens INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'ok',
                error_message TEXT,
                created_at INTEGER NOT NULL
            )
            """.trimIndent()
        )
    }

    companion object {
        private const val DB_NAME = "seshreel_mobile.db"
        private const val DB_VERSION = 2
    }
}
