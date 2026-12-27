package io.seshreel.mobile.ai

import android.util.Base64
import io.seshreel.mobile.domain.AiEditPlan
import io.seshreel.mobile.domain.AiMetadata
import io.seshreel.mobile.domain.AiUsageMetrics
import io.seshreel.mobile.domain.AppConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.util.concurrent.TimeUnit

class GeminiClient {
    var onUsageRecorded: ((episodeId: String?, model: String, operation: String, usage: AiUsageMetrics?, status: String, errorMsg: String?) -> Unit)? = null

    private val http = OkHttpClient.Builder()
        .connectTimeout(30, TimeUnit.SECONDS)
        .readTimeout(120, TimeUnit.SECONDS)
        .writeTimeout(60, TimeUnit.SECONDS)
        .build()

    private val jsonType = "application/json; charset=utf-8".toMediaType()

    suspend fun testConnection(apiKey: String, model: String): Result<Long> =
        withContext(Dispatchers.IO) {
            runCatching {
                val start = System.currentTimeMillis()
                val text = generateContent(
                    apiKey = apiKey,
                    model = model,
                    parts = JSONArray().put(JSONObject().put("text", "Responda apenas: OK")),
                    systemInstruction = null,
                    episodeId = null,
                    operation = "test"
                )
                if (text.isBlank()) throw IllegalStateException("Resposta vazia da API Gemini.")
                System.currentTimeMillis() - start
            }
        }

    suspend fun listModels(apiKey: String): Result<List<String>> = withContext(Dispatchers.IO) {
        runCatching {
            val req = Request.Builder()
                .url("$BASE_URL/models?key=$apiKey")
                .get()
                .build()
            http.newCall(req).execute().use { res ->
                val body = res.body?.string().orEmpty()
                if (!res.isSuccessful) {
                    throw IllegalStateException("Erro HTTP ${res.code} ao listar modelos Gemini.")
                }
                val root = JSONObject(body)
                val items = root.optJSONArray("models") ?: return@runCatching emptyList()
                val out = mutableListOf<String>()
                for (i in 0 until items.length()) {
                    val m = items.optJSONObject(i) ?: continue
                    val name = m.optString("name").removePrefix("models/")
                    val methods = m.optJSONArray("supportedGenerationMethods")
                    var supportsGen = false
                    if (methods != null) {
                        for (j in 0 until methods.length()) {
                            if (methods.optString(j) == "generateContent") supportsGen = true
                        }
                    }
                    if (supportsGen && name.startsWith("gemini")) {
                        out.add(name)
                    }
                }
                out.distinct().sorted()
            }
        }
    }

    suspend fun generateMetadata(
        config: AppConfig,
        apiKey: String,
        projectName: String,
        epNumber: Int,
        durationSecs: Int,
        isShort: Boolean,
        userContext: String?,
        projectCustomPrompt: String?,
        frameFiles: List<File>,
        episodeId: String? = null
    ): Result<AiMetadata> = withContext(Dispatchers.IO) {
        runCatching {
            val parts = JSONArray()
            val promptText = buildString {
                appendLine("Projeto/Playlist: $projectName (#${String.format("%02d", epNumber)})")
                appendLine("Duração: ${durationSecs}s | Formato: ${if (isShort) "Curto (Shorts/TikTok)" else "Longo (YouTube)"}")
                appendLine("Total de frames anexados: ${frameFiles.size}")
                if (!userContext.isNullOrBlank()) {
                    appendLine("Contexto informado pelo usuário: $userContext")
                }
                if (!projectCustomPrompt.isNullOrBlank()) {
                    appendLine("Instruções extras deste projeto: $projectCustomPrompt")
                }
            }
            parts.put(JSONObject().put("text", promptText))
            frameFiles.forEachIndexed { idx, file ->
                parts.put(JSONObject().put("text", "Frame $idx:"))
                parts.put(inlineImagePart(file))
            }

            val raw = generateContent(
                apiKey = apiKey,
                model = config.geminiModel,
                parts = parts,
                systemInstruction = config.metadataPrompt,
                jsonMode = true,
                episodeId = episodeId,
                operation = "metadata"
            )
            val fallback = "$projectName #${String.format("%02d", epNumber)}"
            JsonParser.parseMetadata(raw, fallback)
                ?: throw IllegalStateException("A IA não retornou um JSON válido para título/descrição.")
        }
    }

    suspend fun generateEditPlan(
        config: AppConfig,
        apiKey: String,
        durationSecs: Double,
        isShort: Boolean,
        userContext: String?,
        frameFiles: List<File>,
        episodeId: String? = null
    ): Result<AiEditPlan> = withContext(Dispatchers.IO) {
        runCatching {
            val parts = JSONArray()
            parts.put(
                JSONObject().put(
                    "text",
                    "Duração total: ${String.format("%.1f", durationSecs)}s | Formato: ${if (isShort) "Curto" else "Longo"}\n" +
                        (userContext?.takeIf { it.isNotBlank() }?.let { "Contexto: $it\n" } ?: "") +
                        "Analise os frames distribuídos ao longo do vídeo e sugira os trechos a manter."
                )
            )
            frameFiles.forEachIndexed { idx, file ->
                val approxSec = if (frameFiles.isNotEmpty()) {
                    durationSecs * ((idx + 0.5) / frameFiles.size)
                } else 0.0
                parts.put(JSONObject().put("text", "Frame $idx (~${String.format("%.1f", approxSec)}s):"))
                parts.put(inlineImagePart(file))
            }
            val raw = generateContent(
                apiKey = apiKey,
                model = config.geminiModel,
                parts = parts,
                systemInstruction = config.editPrompt,
                jsonMode = true,
                episodeId = episodeId,
                operation = "edit_plan"
            )
            JsonParser.parseEditPlan(raw)
                ?: throw IllegalStateException("Plano de edição da IA inválido.")
        }
    }

    suspend fun generateAiThumbnail(
        config: AppConfig,
        apiKey: String,
        referenceFrame: File,
        title: String,
        headline: String,
        outFile: File,
        episodeId: String? = null
    ): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            val prompt = config.thumbnailPrompt
                .replace("{accent_color}", config.accentColorHex)
                .replace("{headline}", headline.ifBlank { title })
                .replace("{title}", title)

            val parts = JSONArray()
                .put(JSONObject().put("text", prompt))
                .put(inlineImagePart(referenceFrame))

            val payload = JSONObject()
                .put("contents", JSONArray().put(JSONObject().put("parts", parts)))
                .put(
                    "generationConfig",
                    JSONObject().put("responseModalities", JSONArray().put("IMAGE"))
                )

            val url = "$BASE_URL/models/${config.geminiImageModel}:generateContent"
            val req = Request.Builder()
                .url(url)
                .header("x-goog-api-key", apiKey)
                .post(payload.toString().toRequestBody(jsonType))
                .build()

            http.newCall(req).execute().use { res ->
                val body = res.body?.string().orEmpty()
                if (!res.isSuccessful) {
                    val status = if (res.code == 429) "quota_exceeded" else "error"
                    onUsageRecorded?.invoke(
                        episodeId,
                        config.geminiImageModel,
                        "thumbnail",
                        null,
                        status,
                        "Imagem Gemini falhou (HTTP ${res.code})."
                    )
                    throw IllegalStateException("Imagem Gemini falhou (HTTP ${res.code}).")
                }
                val root = JSONObject(body)
                val usage = parseUsageMetadata(root)
                onUsageRecorded?.invoke(episodeId, config.geminiImageModel, "thumbnail", usage, "ok", null)
                val outParts = root.optJSONArray("candidates")
                    ?.optJSONObject(0)
                    ?.optJSONObject("content")
                    ?.optJSONArray("parts")
                    ?: throw IllegalStateException("Resposta sem imagem.")
                for (i in 0 until outParts.length()) {
                    val inline = outParts.optJSONObject(i)?.optJSONObject("inlineData") ?: continue
                    val b64 = inline.optString("data")
                    if (b64.isNotBlank()) {
                        val bytes = Base64.decode(b64, Base64.DEFAULT)
                        outFile.parentFile?.mkdirs()
                        FileOutputStream(outFile).use { it.write(bytes) }
                        return@runCatching
                    }
                }
                throw IllegalStateException("Nenhuma imagem retornada pela API.")
            }
        }
    }

    private fun generateContent(
        apiKey: String,
        model: String,
        parts: JSONArray,
        systemInstruction: String?,
        jsonMode: Boolean = false,
        episodeId: String? = null,
        operation: String = "metadata"
    ): String {
        val cleanModel = model.trim().removePrefix("models/").ifEmpty { "gemini-2.5-flash" }
        val payload = JSONObject()
            .put("contents", JSONArray().put(JSONObject().put("parts", parts)))

        if (!systemInstruction.isNullOrBlank()) {
            payload.put(
                "systemInstruction",
                JSONObject().put("parts", JSONArray().put(JSONObject().put("text", systemInstruction)))
            )
        }
        if (jsonMode) {
            payload.put(
                "generationConfig",
                JSONObject().put("responseMimeType", "application/json")
            )
        }

        val url = "$BASE_URL/models/$cleanModel:generateContent"
        val req = Request.Builder()
            .url(url)
            .header("x-goog-api-key", apiKey)
            .post(payload.toString().toRequestBody(jsonType))
            .build()

        http.newCall(req).execute().use { res ->
            val body = res.body?.string().orEmpty()
            if (!res.isSuccessful) {
                val msg = runCatching {
                    JSONObject(body).optJSONObject("error")?.optString("message")
                }.getOrNull().orEmpty()
                val errText = "Erro Gemini HTTP ${res.code}" + if (msg.isNotBlank()) ": $msg" else ""
                val status = if (res.code == 429) "quota_exceeded" else "error"
                onUsageRecorded?.invoke(episodeId, cleanModel, operation, null, status, errText)
                throw IllegalStateException(errText)
            }
            val root = JSONObject(body)
            val usage = parseUsageMetadata(root)
            onUsageRecorded?.invoke(episodeId, cleanModel, operation, usage, "ok", null)
            val respParts = root.optJSONArray("candidates")
                ?.optJSONObject(0)
                ?.optJSONObject("content")
                ?.optJSONArray("parts")
                ?: return ""
            var fallback = ""
            for (i in 0 until respParts.length()) {
                val p = respParts.optJSONObject(i) ?: continue
                val txt = p.optString("text")
                if (txt.isBlank()) continue
                if (fallback.isEmpty()) fallback = txt
                if (!p.optBoolean("thought", false)) return txt
            }
            return fallback
        }
    }

    private fun parseUsageMetadata(root: JSONObject): AiUsageMetrics? {
        val meta = root.optJSONObject("usageMetadata") ?: return null
        val input = meta.optLong("promptTokenCount", 0L)
        val output = meta.optLong("candidatesTokenCount", 0L) + meta.optLong("thoughtsTokenCount", 0L)
        val total = meta.optLong("totalTokenCount", input + output)
        return AiUsageMetrics(inputTokens = input, outputTokens = output, totalTokens = total)
    }

    private fun inlineImagePart(file: File): JSONObject {
        val b64 = Base64.encodeToString(file.readBytes(), Base64.NO_WRAP)
        return JSONObject().put(
            "inlineData",
            JSONObject()
                .put("mimeType", "image/jpeg")
                .put("data", b64)
        )
    }

    companion object {
        private const val BASE_URL = "https://generativelanguage.googleapis.com/v1beta"
    }
}
