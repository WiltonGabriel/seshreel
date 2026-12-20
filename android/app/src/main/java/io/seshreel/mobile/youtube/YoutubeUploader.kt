package io.seshreel.mobile.youtube

import io.seshreel.mobile.domain.YoutubePrivacy
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.asRequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.RandomAccessFile
import java.util.concurrent.TimeUnit
import kotlin.math.min

class YoutubeUploader {
    private val http = OkHttpClient.Builder()
        .connectTimeout(30, TimeUnit.SECONDS)
        .readTimeout(180, TimeUnit.SECONDS)
        .writeTimeout(180, TimeUnit.SECONDS)
        .build()

    private val jsonType = "application/json; charset=utf-8".toMediaType()
    private val videoType = "video/mp4".toMediaType()

    suspend fun fetchChannelTitle(accessToken: String): String? = withContext(Dispatchers.IO) {
        runCatching {
            val req = Request.Builder()
                .url("$YT_API/channels?part=snippet&mine=true")
                .header("Authorization", "Bearer $accessToken")
                .get()
                .build()
            http.newCall(req).execute().use { res ->
                if (!res.isSuccessful) return@runCatching null
                val root = JSONObject(res.body?.string().orEmpty())
                root.optJSONArray("items")?.optJSONObject(0)
                    ?.optJSONObject("snippet")
                    ?.optString("title")
                    ?.takeIf { it.isNotBlank() }
            }
        }.getOrNull()
    }

    suspend fun uploadVideoResumable(
        accessToken: String,
        videoFile: File,
        titleRaw: String,
        descriptionRaw: String,
        tagsRaw: List<String>,
        privacy: YoutubePrivacy,
        isShort: Boolean,
        shortAutoHashtag: Boolean,
        onProgress: (uploadedBytes: Long) -> Unit
    ): Result<String> = withContext(Dispatchers.IO) {
        runCatching {
            var title = titleRaw.trim()
            var desc = descriptionRaw.trim()
            val tags = tagsRaw.toMutableList()
            if (isShort && shortAutoHashtag) {
                if (!title.lowercase().contains("#shorts") && title.length <= 91) {
                    title = "$title #Shorts"
                }
                if (!desc.lowercase().contains("#shorts")) {
                    desc = if (desc.isEmpty()) "#Shorts" else "$desc\n\n#Shorts"
                }
                if (tags.none { it.equals("shorts", ignoreCase = true) }) tags.add("shorts")
            }

            // Safety policy: strictly Private or Unlisted (never Public).
            val safePrivacy = when (privacy) {
                YoutubePrivacy.Unlisted -> "unlisted"
                YoutubePrivacy.Private -> "private"
            }

            val metaJson = JSONObject()
                .put(
                    "snippet",
                    JSONObject()
                        .put("title", title.take(100))
                        .put("description", desc.take(4900))
                        .put("tags", JSONArray(tags.take(20)))
                        .put("categoryId", "22")
                )
                .put(
                    "status",
                    JSONObject()
                        .put("privacyStatus", safePrivacy)
                        .put("selfDeclaredMadeForKids", false)
                )

            val totalSize = videoFile.length()
            if (totalSize <= 0L) {
                throw IllegalStateException("Arquivo de vídeo está vazio ou inacessível.")
            }
            val initReq = Request.Builder()
                .url("$YT_UPLOAD/videos?uploadType=resumable&part=snippet,status")
                .header("Authorization", "Bearer $accessToken")
                .header("X-Upload-Content-Length", totalSize.toString())
                .header("X-Upload-Content-Type", "video/mp4")
                .post(metaJson.toString().toRequestBody(jsonType))
                .build()

            val uploadUrl = http.newCall(initReq).execute().use { res ->
                if (!res.isSuccessful) {
                    val body = res.body?.string().orEmpty()
                    throw IllegalStateException("Falha ao iniciar upload YouTube (HTTP ${res.code}): ${body.take(180)}")
                }
                res.header("Location")
                    ?: throw IllegalStateException("YouTube não retornou URL de upload resumível.")
            }

            var offset = 0L
            var videoId: String? = null
            var retries = 0
            val chunk = ByteArray(CHUNK_SIZE)
            RandomAccessFile(videoFile, "r").use { raf ->
                while (offset < totalSize && videoId == null) {
                    val toRead = min(CHUNK_SIZE.toLong(), totalSize - offset).toInt()
                    raf.seek(offset)
                    val read = raf.read(chunk, 0, toRead)
                    if (read <= 0) break
                    val endByte = offset + read - 1
                    val reqBody = chunk.toRequestBody(videoType, 0, read)
                    val putReq = Request.Builder()
                        .url(uploadUrl)
                        .header("Content-Range", "bytes $offset-$endByte/$totalSize")
                        .put(reqBody)
                        .build()
                    val outcome: Pair<Long?, String?>? = try {
                        http.newCall(putReq).execute().use { res ->
                            when (res.code) {
                                308 -> {
                                    retries = 0
                                    val rangeHeader = res.header("Range")
                                    val ackedEnd = rangeHeader?.substringAfter("-", "")?.toLongOrNull()
                                    val nextOffset = if (ackedEnd != null && ackedEnd >= 0L) ackedEnd + 1L else offset + read
                                    nextOffset to null
                                }
                                200, 201 -> {
                                    val body = res.body?.string().orEmpty()
                                    val id = JSONObject(body).optString("id")
                                    if (id.isBlank()) throw IllegalStateException("Upload concluído sem videoId.")
                                    totalSize to id
                                }
                                500, 502, 503, 504 -> null
                                else -> {
                                    val err = res.body?.string().orEmpty().take(180)
                                    throw IllegalStateException("Erro no envio ao YouTube (HTTP ${res.code}): $err")
                                }
                            }
                        }
                    } catch (_: java.io.IOException) {
                        null
                    }

                    if (outcome == null) {
                        if (retries >= 3) {
                            throw IllegalStateException("Conexão instável durante o envio ao YouTube. Tente novamente.")
                        }
                        retries += 1
                        kotlinx.coroutines.delay(1500L * retries)
                        val probeReq = Request.Builder()
                            .url(uploadUrl)
                            .header("Content-Range", "bytes */$totalSize")
                            .put(ByteArray(0).toRequestBody(videoType))
                            .build()
                        val recoveredOffset = runCatching {
                            http.newCall(probeReq).execute().use { probeRes ->
                                if (probeRes.code == 308) {
                                    probeRes.header("Range")?.substringAfter("-", "")?.toLongOrNull()?.plus(1L)
                                } else null
                            }
                        }.getOrNull()
                        if (recoveredOffset != null && recoveredOffset in 0L..totalSize) {
                            offset = recoveredOffset
                            onProgress(offset)
                        }
                        continue
                    }

                    val (nextOffset, completedId) = outcome
                    if (nextOffset != null) {
                        offset = nextOffset
                        onProgress(offset)
                    }
                    if (completedId != null) {
                        videoId = completedId
                    }
                }
            }
            videoId ?: throw IllegalStateException("Upload finalizado inesperadamente sem confirmação.")
        }
    }

    suspend fun setThumbnail(
        accessToken: String,
        videoId: String,
        thumbnailFile: File
    ): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            val mediaType = if (thumbnailFile.name.endsWith(".png", true)) "image/png" else "image/jpeg"
            val req = Request.Builder()
                .url("$YT_UPLOAD/thumbnails/set?videoId=$videoId")
                .header("Authorization", "Bearer $accessToken")
                .post(thumbnailFile.asRequestBody(mediaType.toMediaType()))
                .build()
            http.newCall(req).execute().use { res ->
                if (!res.isSuccessful) {
                    throw IllegalStateException("Capa recusada pelo YouTube (HTTP ${res.code}).")
                }
            }
        }
    }

    suspend fun ensurePlaylist(
        accessToken: String,
        title: String,
        privacy: YoutubePrivacy
    ): Result<String> = withContext(Dispatchers.IO) {
        runCatching {
            val listReq = Request.Builder()
                .url("$YT_API/playlists?part=snippet&mine=true&maxResults=50")
                .header("Authorization", "Bearer $accessToken")
                .get()
                .build()
            http.newCall(listReq).execute().use { res ->
                if (res.isSuccessful) {
                    val items = JSONObject(res.body?.string().orEmpty()).optJSONArray("items")
                    if (items != null) {
                        for (i in 0 until items.length()) {
                            val item = items.optJSONObject(i) ?: continue
                            val t = item.optJSONObject("snippet")?.optString("title").orEmpty()
                            if (t.equals(title.trim(), ignoreCase = true)) {
                                return@runCatching item.getString("id")
                            }
                        }
                    }
                }
            }

            val body = JSONObject()
                .put("snippet", JSONObject().put("title", title.trim()))
                .put("status", JSONObject().put("privacyStatus", privacy.apiValue))
            val createReq = Request.Builder()
                .url("$YT_API/playlists?part=snippet,status")
                .header("Authorization", "Bearer $accessToken")
                .post(body.toString().toRequestBody(jsonType))
                .build()
            http.newCall(createReq).execute().use { res ->
                val text = res.body?.string().orEmpty()
                if (!res.isSuccessful) throw IllegalStateException("Erro ao criar playlist (HTTP ${res.code}).")
                JSONObject(text).getString("id")
            }
        }
    }

    suspend fun addToPlaylist(
        accessToken: String,
        playlistId: String,
        videoId: String
    ): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            val body = JSONObject().put(
                "snippet",
                JSONObject()
                    .put("playlistId", playlistId)
                    .put(
                        "resourceId",
                        JSONObject()
                            .put("kind", "youtube#video")
                            .put("videoId", videoId)
                    )
            )
            val req = Request.Builder()
                .url("$YT_API/playlistItems?part=snippet")
                .header("Authorization", "Bearer $accessToken")
                .post(body.toString().toRequestBody(jsonType))
                .build()
            http.newCall(req).execute().use { res ->
                if (!res.isSuccessful) throw IllegalStateException("Erro ao adicionar na playlist (HTTP ${res.code}).")
            }
        }
    }

    companion object {
        private const val CHUNK_SIZE = 4 * 1024 * 1024 // 4 MiB (mobile-friendly multiple of 256 KiB)
        private const val YT_API = "https://www.googleapis.com/youtube/v3"
        private const val YT_UPLOAD = "https://www.googleapis.com/upload/youtube/v3"
    }
}
