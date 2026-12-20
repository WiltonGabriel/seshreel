package io.seshreel.mobile.youtube

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.util.Base64
import androidx.browser.customtabs.CustomTabsIntent
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.FormBody
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONObject
import java.io.BufferedReader
import java.io.InputStreamReader
import java.net.InetAddress
import java.net.ServerSocket
import java.net.URLDecoder
import java.net.URLEncoder
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.concurrent.TimeUnit

data class YoutubeClientCredentials(
    val clientId: String,
    val clientSecret: String
)

data class YoutubeOAuthTokens(
    val accessToken: String,
    val refreshToken: String,
    val expiresAtEpochMs: Long
) {
    fun isExpired(): Boolean = System.currentTimeMillis() >= expiresAtEpochMs - 60_000L

    fun toJson(): String = JSONObject()
        .put("access_token", accessToken)
        .put("refresh_token", refreshToken)
        .put("expires_at_ms", expiresAtEpochMs)
        .toString()

    companion object {
        fun fromJson(raw: String): YoutubeOAuthTokens? = runCatching {
            val o = JSONObject(raw)
            YoutubeOAuthTokens(
                accessToken = o.getString("access_token"),
                refreshToken = o.optString("refresh_token", ""),
                expiresAtEpochMs = o.optLong("expires_at_ms", 0L)
            )
        }.getOrNull()
    }
}

object YoutubeOAuth {
    private const val AUTH_ENDPOINT = "https://accounts.google.com/o/oauth2/v2/auth"
    private const val TOKEN_ENDPOINT = "https://oauth2.googleapis.com/token"
    private const val SCOPE = "https://www.googleapis.com/auth/youtube"

    private val secureRandom = SecureRandom()

    private val http = OkHttpClient.Builder()
        .connectTimeout(20, TimeUnit.SECONDS)
        .readTimeout(30, TimeUnit.SECONDS)
        .build()

    fun parseClientCredentials(rawJson: String): YoutubeClientCredentials? = runCatching {
        val root = JSONObject(rawJson.trim())
        val inner = root.optJSONObject("installed") ?: root.optJSONObject("web") ?: root
        val id = inner.optString("client_id").trim()
        val secret = inner.optString("client_secret").trim()
        if (id.isEmpty()) null else YoutubeClientCredentials(id, secret)
    }.getOrNull()

    suspend fun runLoopbackAuth(
        context: Context,
        creds: YoutubeClientCredentials
    ): Result<YoutubeOAuthTokens> = withContext(Dispatchers.IO) {
        runCatching {
            val verifier = generatePkceVerifier()
            val challenge = computeS256Challenge(verifier)
            val state = generatePkceVerifier().take(24)

            val server = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))
            server.soTimeout = 180_000
            val redirectUri = "http://127.0.0.1:${server.localPort}/callback"

            val authUrl = buildString {
                append(AUTH_ENDPOINT)
                append("?client_id=").append(enc(creds.clientId))
                append("&redirect_uri=").append(enc(redirectUri))
                append("&response_type=code")
                append("&scope=").append(enc(SCOPE))
                append("&access_type=offline")
                append("&prompt=consent")
                append("&state=").append(enc(state))
                append("&code_challenge=").append(enc(challenge))
                append("&code_challenge_method=S256")
            }

            withContext(Dispatchers.Main) {
                runCatching {
                    CustomTabsIntent.Builder().build().launchUrl(context, Uri.parse(authUrl))
                }.onFailure {
                    context.startActivity(
                        Intent(Intent.ACTION_VIEW, Uri.parse(authUrl))
                            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    )
                }
            }

            val code = kotlinx.coroutines.suspendCancellableCoroutine<String> { cont ->
                cont.invokeOnCancellation { runCatching { server.close() } }
                try {
                    server.use { ss ->
                        var resolved: String? = null
                        while (resolved == null && cont.isActive) {
                            ss.accept().use { socket ->
                                val reader = BufferedReader(InputStreamReader(socket.getInputStream()))
                                val firstLine = reader.readLine().orEmpty()
                                // Drain headers so browser does not hit TCP RST.
                                var headerLine = reader.readLine()
                                while (!headerLine.isNullOrEmpty()) {
                                    headerLine = reader.readLine()
                                }
                                if (firstLine.isBlank()) {
                                    return@use
                                }
                                val pathAndQuery = firstLine.split(" ").getOrNull(1).orEmpty()
                                if (pathAndQuery.startsWith("/favicon.ico") ||
                                    (!pathAndQuery.startsWith("/callback") && !pathAndQuery.contains("code=") && !pathAndQuery.contains("error="))
                                ) {
                                    val noContent = "HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n"
                                    socket.getOutputStream().write(noContent.toByteArray(Charsets.UTF_8))
                                    socket.getOutputStream().flush()
                                    return@use
                                }

                                val query = firstLine.substringAfter("?", "").substringBefore(" ")
                                val params = parseQuery(query)

                                val err = params["error"]
                                val ok = err == null && params["state"] == state && !params["code"].isNullOrBlank()
                                val html = if (ok) {
                                    "<html><body style='font-family:sans-serif;text-align:center;padding:48px;background:#0b0d14;color:#f8fafc;'>" +
                                        "<h2>Conta conectada!</h2><p>Pode voltar para o aplicativo SeshReel.</p></body></html>"
                                } else {
                                    "<html><body style='font-family:sans-serif;text-align:center;padding:48px;background:#0b0d14;color:#f8fafc;'>" +
                                        "<h2>Autorização cancelada</h2><p>Volte ao SeshReel para tentar novamente.</p></body></html>"
                                }
                                val resp = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n$html"
                                socket.getOutputStream().write(resp.toByteArray(Charsets.UTF_8))
                                socket.getOutputStream().flush()

                                if (!ok) {
                                    throw IllegalStateException("Autorização Google não concluída (${err ?: "cancelado"}). ")
                                }
                                resolved = params["code"]!!
                            }
                        }
                        if (cont.isActive) {
                            cont.resumeWith(Result.success(resolved ?: throw IllegalStateException("Autorização cancelada.")))
                        }
                    }
                } catch (e: Exception) {
                    if (cont.isActive) {
                        cont.resumeWith(Result.failure(e))
                    }
                }
            }

            exchangeCodeForTokens(creds, code, redirectUri, verifier)
        }
    }

    suspend fun refreshAccessToken(
        creds: YoutubeClientCredentials,
        current: YoutubeOAuthTokens
    ): Result<YoutubeOAuthTokens> = withContext(Dispatchers.IO) {
        runCatching {
            if (current.refreshToken.isBlank()) {
                throw IllegalStateException("Sessão expirada. Reconecte a conta Google em Ajustes.")
            }
            val form = FormBody.Builder()
                .add("client_id", creds.clientId)
                .apply { if (creds.clientSecret.isNotBlank()) add("client_secret", creds.clientSecret) }
                .add("refresh_token", current.refreshToken)
                .add("grant_type", "refresh_token")
                .build()
            val req = Request.Builder().url(TOKEN_ENDPOINT).post(form).build()
            http.newCall(req).execute().use { res ->
                val body = res.body?.string().orEmpty()
                if (!res.isSuccessful) {
                    throw IllegalStateException("Falha ao renovar login Google (HTTP ${res.code}). Reconecte a conta.")
                }
                val obj = JSONObject(body)
                YoutubeOAuthTokens(
                    accessToken = obj.getString("access_token"),
                    refreshToken = obj.optString("refresh_token", current.refreshToken).ifBlank { current.refreshToken },
                    expiresAtEpochMs = System.currentTimeMillis() + obj.optLong("expires_in", 3600L) * 1000L
                )
            }
        }
    }

    private fun exchangeCodeForTokens(
        creds: YoutubeClientCredentials,
        code: String,
        redirectUri: String,
        verifier: String
    ): YoutubeOAuthTokens {
        val form = FormBody.Builder()
            .add("client_id", creds.clientId)
            .apply { if (creds.clientSecret.isNotBlank()) add("client_secret", creds.clientSecret) }
            .add("code", code)
            .add("code_verifier", verifier)
            .add("redirect_uri", redirectUri)
            .add("grant_type", "authorization_code")
            .build()
        val req = Request.Builder().url(TOKEN_ENDPOINT).post(form).build()
        http.newCall(req).execute().use { res ->
            val body = res.body?.string().orEmpty()
            if (!res.isSuccessful) {
                throw IllegalStateException("Troca de token OAuth falhou (HTTP ${res.code}).")
            }
            val obj = JSONObject(body)
            return YoutubeOAuthTokens(
                accessToken = obj.getString("access_token"),
                refreshToken = obj.optString("refresh_token", ""),
                expiresAtEpochMs = System.currentTimeMillis() + obj.optLong("expires_in", 3600L) * 1000L
            )
        }
    }

    private fun generatePkceVerifier(): String {
        val bytes = ByteArray(32)
        secureRandom.nextBytes(bytes)
        return Base64.encodeToString(bytes, Base64.URL_SAFE or Base64.NO_PADDING or Base64.NO_WRAP)
    }

    private fun computeS256Challenge(verifier: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(verifier.toByteArray(Charsets.US_ASCII))
        return Base64.encodeToString(digest, Base64.URL_SAFE or Base64.NO_PADDING or Base64.NO_WRAP)
    }

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")

    private fun parseQuery(query: String): Map<String, String> =
        query.split("&")
            .mapNotNull { part ->
                val idx = part.indexOf('=')
                if (idx <= 0) null
                else URLDecoder.decode(part.substring(0, idx), "UTF-8") to
                    URLDecoder.decode(part.substring(idx + 1), "UTF-8")
            }
            .toMap()
}
