package io.seshreel.mobile

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.core.content.IntentCompat
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ReceiptLong
import androidx.compose.material.icons.rounded.CloudUpload
import androidx.compose.material.icons.rounded.DataUsage
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.seshreel.mobile.data.AppRepositories
import io.seshreel.mobile.data.LocalDb
import io.seshreel.mobile.data.SecretVault
import io.seshreel.mobile.domain.LogLevel
import io.seshreel.mobile.domain.UploadOptions
import io.seshreel.mobile.domain.YoutubeAuthStatus
import io.seshreel.mobile.pipeline.VideoPipeline
import io.seshreel.mobile.ui.screens.HistoryScreen
import io.seshreel.mobile.ui.screens.LogsScreen
import io.seshreel.mobile.ui.screens.ProjectsScreen
import io.seshreel.mobile.ui.screens.QueueScreen
import io.seshreel.mobile.ui.screens.QuotaScreen
import io.seshreel.mobile.ui.screens.SettingsScreen
import io.seshreel.mobile.ui.screens.WizardScreen
import io.seshreel.mobile.ui.theme.SeshReelTheme
import io.seshreel.mobile.ui.theme.SrColors
import io.seshreel.mobile.youtube.YoutubeOAuth
import kotlinx.coroutines.launch

enum class MobileTab(val label: String, val icon: ImageVector) {
    Fila("Fila", Icons.Rounded.CloudUpload),
    Projetos("Projetos", Icons.Rounded.Folder),
    Cota("Cota", Icons.Rounded.DataUsage),
    Historico("Histórico", Icons.Rounded.History),
    Ajustes("Ajustes", Icons.Rounded.Settings)
}

class MainActivity : ComponentActivity() {
    private lateinit var vault: SecretVault
    private lateinit var repos: AppRepositories
    private lateinit var pipeline: VideoPipeline
    private val sharedUris = mutableStateListOf<Uri>()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
        )

        val app = application as SeshReelApp
        vault = app.vault
        repos = app.repos
        pipeline = app.pipeline

        if (savedInstanceState == null) {
            repos.log(LogLevel.Info, "system", "SeshReel Mobile v${BuildConfig.VERSION_NAME} iniciado.")
        }
        extractSharedVideos(intent)

        setContent {
            val config by repos.config.collectAsState()
            SeshReelTheme(preference = config.theme) {
                SeshReelMobileApp(
                    activity = this,
                    repos = repos,
                    vault = vault,
                    pipeline = pipeline,
                    sharedUris = sharedUris
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        extractSharedVideos(intent)
    }

    private fun extractSharedVideos(intent: Intent?) {
        if (intent == null) return
        when (intent.action) {
            Intent.ACTION_SEND -> {
                val uri: Uri? = IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java)
                if (uri != null && !sharedUris.contains(uri)) {
                    sharedUris.add(uri)
                }
            }
            Intent.ACTION_SEND_MULTIPLE -> {
                val list: ArrayList<Uri>? = IntentCompat.getParcelableArrayListExtra(
                    intent,
                    Intent.EXTRA_STREAM,
                    Uri::class.java
                )
                list?.forEach { uri ->
                    if (!sharedUris.contains(uri)) sharedUris.add(uri)
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SeshReelMobileApp(
    activity: ComponentActivity,
    repos: AppRepositories,
    vault: SecretVault,
    pipeline: VideoPipeline,
    sharedUris: MutableList<Uri>
) {
    val scope = rememberCoroutineScope()
    val config by repos.config.collectAsState()
    val projects by repos.projects.collectAsState()
    val episodes by repos.episodes.collectAsState()
    val quota by repos.quota.collectAsState()
    val logs by repos.logs.collectAsState()

    var activeTab by remember { mutableStateOf(MobileTab.Fila) }
    var showLogs by remember { mutableStateOf(false) }
    var showWizard by remember { mutableStateOf(!config.wizardCompleted) }
    var uploadOptions by remember { mutableStateOf(UploadOptions(projectId = projects.firstOrNull()?.id)) }
    var cacheBytes by remember { mutableStateOf(0L) }
    androidx.compose.runtime.LaunchedEffect(episodes.size, activeTab == MobileTab.Cota) {
        cacheBytes = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
            pipeline.calculateCacheBytes()
        }
    }

    var ytStatus by remember {
        mutableStateOf(
            YoutubeAuthStatus(
                configured = vault.contains(SecretVault.KEY_YT_CLIENT),
                connected = vault.contains(SecretVault.KEY_YT_TOKENS),
                channelTitle = vault.get(SecretVault.KEY_YT_CHANNEL_TITLE)
            )
        )
    }
    var hasApiKey by remember { mutableStateOf(vault.contains(SecretVault.KEY_AI_API_KEY)) }
    var aiStatusMsg by remember { mutableStateOf<String?>(null) }
    var ytStatusMsg by remember { mutableStateOf<String?>(null) }
    var aiTesting by remember { mutableStateOf(false) }
    var ytConnecting by remember { mutableStateOf(false) }
    var discoveredModels by remember { mutableStateOf<List<String>>(emptyList()) }

    val videoPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenMultipleDocuments()
    ) { uris ->
        if (uris.isNotEmpty()) {
            pipeline.enqueueVideos(uris, uploadOptions)
            uploadOptions = uploadOptions.copy(
                userContext = "",
                customTitle = "",
                customThumbnailUri = null
            )
            activeTab = MobileTab.Fila
        }
    }

    val thumbPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            uploadOptions = uploadOptions.copy(
                skipThumbnail = false,
                customThumbnailUri = uri.toString()
            )
        }
    }

    val clientJsonPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            runCatching {
                val text = activity.contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() }.orEmpty()
                val creds = YoutubeOAuth.parseClientCredentials(text)
                if (creds != null) {
                    vault.set(SecretVault.KEY_YT_CLIENT, text)
                    ytStatus = ytStatus.copy(configured = true)
                    ytStatusMsg = "Credenciais importadas! Agora conecte a conta Google."
                    repos.log(LogLevel.Info, "youtube", "Credenciais client_secret.json importadas.")
                } else {
                    ytStatusMsg = "Arquivo JSON inválido. Use o client_secret.json do Google Cloud."
                    repos.log(LogLevel.Error, "youtube", "Arquivo JSON inválido.")
                }
            }
        }
    }

    fun saveYoutubeJson(raw: String): Boolean {
        val creds = YoutubeOAuth.parseClientCredentials(raw) ?: run {
            ytStatusMsg = "JSON inválido. Cole o conteúdo completo do client_secret.json."
            return false
        }
        vault.set(SecretVault.KEY_YT_CLIENT, raw.trim())
        ytStatus = ytStatus.copy(configured = true)
        ytStatusMsg = "Credenciais salvas! Agora toque em Conectar conta Google."
        repos.log(LogLevel.Info, "youtube", "Credenciais OAuth salvas (client_id=${creds.clientId.take(12)}…).")
        return true
    }

    fun connectYoutube() {
        val raw = vault.get(SecretVault.KEY_YT_CLIENT) ?: return
        val creds = YoutubeOAuth.parseClientCredentials(raw) ?: return
        ytConnecting = true
        ytStatusMsg = "Abrindo login do Google…"
        scope.launch {
            YoutubeOAuth.runLoopbackAuth(activity, creds)
                .onSuccess { tokens ->
                    vault.set(SecretVault.KEY_YT_TOKENS, tokens.toJson())
                    val channel = pipeline.youtube.fetchChannelTitle(tokens.accessToken)
                    if (!channel.isNullOrBlank()) vault.set(SecretVault.KEY_YT_CHANNEL_TITLE, channel)
                    ytStatus = YoutubeAuthStatus(configured = true, connected = true, channelTitle = channel)
                    ytStatusMsg = "Canal conectado: ${channel ?: "YouTube"}"
                    repos.log(LogLevel.Info, "youtube", "Conta Google conectada: ${channel ?: "YouTube"}")
                }
                .onFailure { err ->
                    ytStatusMsg = "Falha no login Google: ${err.message}"
                    repos.log(LogLevel.Error, "youtube", "Falha no login Google: ${err.message}")
                }
            ytConnecting = false
        }
    }

    fun disconnectYoutube() {
        vault.remove(SecretVault.KEY_YT_TOKENS)
        vault.remove(SecretVault.KEY_YT_CHANNEL_TITLE)
        ytStatus = ytStatus.copy(connected = false, channelTitle = null)
        ytStatusMsg = "Conta Google desconectada."
        repos.log(LogLevel.Info, "youtube", "Conta Google desconectada.")
    }

    fun saveApiKey(key: String) {
        val clean = key.trim()
        if (clean.isEmpty()) return
        vault.set(SecretVault.KEY_AI_API_KEY, clean)
        hasApiKey = true
        repos.log(LogLevel.Info, "ai", "Chave API Gemini salva com segurança.")
    }

    fun testAi(keyDraft: String, model: String) {
        val key = keyDraft.trim().ifEmpty { vault.get(SecretVault.KEY_AI_API_KEY).orEmpty() }
        if (key.isBlank()) {
            aiStatusMsg = "Cole uma chave da API Gemini primeiro."
            return
        }
        aiTesting = true
        aiStatusMsg = "Testando conexão com $model…"
        scope.launch {
            pipeline.gemini.testConnection(key, model)
                .onSuccess { ms ->
                    aiStatusMsg = "IA conectada! $model (${ms}ms)"
                    repos.log(LogLevel.Info, "ai", "Teste Gemini OK: $model (${ms}ms)")
                }
                .onFailure { err ->
                    aiStatusMsg = "Erro: ${err.message}"
                    repos.log(LogLevel.Error, "ai", "Teste Gemini falhou: ${err.message}")
                }
            aiTesting = false
        }
    }

    fun discoverModels(keyDraft: String) {
        val key = keyDraft.trim().ifEmpty { vault.get(SecretVault.KEY_AI_API_KEY).orEmpty() }
        if (key.isBlank()) {
            aiStatusMsg = "Cole uma chave da API Gemini primeiro."
            return
        }
        scope.launch {
            pipeline.gemini.listModels(key)
                .onSuccess { list ->
                    discoveredModels = list
                    aiStatusMsg = "${list.size} modelo(s) encontrados."
                }
                .onFailure { err ->
                    aiStatusMsg = "Falha ao descobrir modelos: ${err.message}"
                }
        }
    }

    val errorCount = remember(logs) { logs.count { it.level == LogLevel.Error } }
    val scheme = MaterialTheme.colorScheme

    // Single top-level BackHandler (reliable on Android 16 predictive back).
    val canHandleBack = showLogs || (showWizard && config.wizardCompleted) || activeTab != MobileTab.Fila
    BackHandler(enabled = canHandleBack) {
        when {
            showLogs -> showLogs = false
            showWizard && config.wizardCompleted -> showWizard = false
            activeTab != MobileTab.Fila -> activeTab = MobileTab.Fila
        }
    }

    if (showWizard) {
        Surface(
            color = scheme.background,
            contentColor = scheme.onBackground,
            modifier = Modifier.fillMaxSize()
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .navigationBarsPadding()
            ) {
                WizardScreen(
                    config = config,
                    ytStatus = ytStatus,
                    hasApiKey = hasApiKey,
                    aiStatusMessage = aiStatusMsg,
                    ytStatusMessage = ytStatusMsg,
                    aiTesting = aiTesting,
                    ytConnecting = ytConnecting,
                    discoveredModels = discoveredModels,
                    onSaveYoutubeJson = ::saveYoutubeJson,
                    onPickClientJson = { clientJsonPicker.launch(arrayOf("application/json", "*/*")) },
                    onConnectYoutube = ::connectYoutube,
                    onSaveApiKey = ::saveApiKey,
                    onTestAi = ::testAi,
                    onDiscoverModels = ::discoverModels,
                    onFinish = { next ->
                        repos.saveConfig(next)
                        showWizard = false
                    },
                    onSkip = {
                        repos.saveConfig(config.copy(wizardCompleted = true))
                        showWizard = false
                    }
                )
            }
        }
        return
    }

    if (showLogs) {
        Surface(
            color = scheme.background,
            contentColor = scheme.onBackground,
            modifier = Modifier.fillMaxSize()
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .navigationBarsPadding()
            ) {
                LogsScreen(
                    logs = logs,
                    exportDiagnostics = repos::exportDiagnosticsText,
                    onClearLogs = repos::clearLogs,
                    onClose = { showLogs = false }
                )
            }
        }
        return
    }

    Scaffold(
        containerColor = scheme.background,
        topBar = {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(containerColor = scheme.background),
                title = {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(30.dp)
                                .clip(RoundedCornerShape(9.dp))
                                .background(SrColors.Indigo),
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(Icons.Rounded.PlayArrow, null, tint = Color.White, modifier = Modifier.size(19.dp))
                        }
                        Text(
                            "SeshReel",
                            fontWeight = FontWeight.Bold,
                            fontSize = 19.sp
                        )
                    }
                },
                actions = {
                    IconButton(onClick = { showLogs = true }) {
                        BadgedBox(
                            badge = {
                                if (errorCount > 0) {
                                    Badge(
                                        containerColor = SrColors.Error,
                                        contentColor = androidx.compose.ui.graphics.Color.White
                                    ) {
                                        Text(errorCount.toString(), fontSize = 10.sp)
                                    }
                                }
                            }
                        ) {
                            Icon(Icons.AutoMirrored.Rounded.ReceiptLong, contentDescription = "Logs")
                        }
                    }
                }
            )
        },
        bottomBar = {
            NavigationBar(containerColor = scheme.surface) {
                MobileTab.entries.forEach { tab ->
                    NavigationBarItem(
                        selected = activeTab == tab,
                        onClick = { activeTab = tab },
                        icon = { Icon(tab.icon, contentDescription = tab.label) },
                        label = { Text(tab.label, fontSize = 11.sp, maxLines = 1) }
                    )
                }
            }
        }
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
        ) {
            when (activeTab) {
                MobileTab.Fila -> QueueScreen(
                    config = config,
                    projects = projects,
                    episodes = episodes,
                    options = uploadOptions,
                    pendingSharedCount = sharedUris.size,
                    onOptionsChange = { uploadOptions = it },
                    onPickVideos = { videoPicker.launch(arrayOf("video/*")) },
                    onPickCustomThumbnail = { thumbPicker.launch(arrayOf("image/*")) },
                    onProcessShared = {
                        val copy = sharedUris.toList()
                        sharedUris.clear()
                        pipeline.enqueueVideos(copy, uploadOptions)
                        uploadOptions = uploadOptions.copy(
                            userContext = "",
                            customTitle = "",
                            customThumbnailUri = null
                        )
                    },
                    onClearShared = { sharedUris.clear() },
                    onApprove = pipeline::approveEpisode,
                    onRetry = pipeline::retryEpisode,
                    onTogglePause = pipeline::togglePause,
                    onCancel = pipeline::cancelEpisode
                )
                MobileTab.Projetos -> ProjectsScreen(
                    projects = projects,
                    onCreateProject = { name, autoPl, prompt ->
                        repos.createProject(name, autoPl, prompt)
                    },
                    onUpdateProject = repos::updateProject,
                    onDeleteProject = repos::deleteProject
                )
                MobileTab.Cota -> QuotaScreen(
                    quota = quota,
                    cacheBytes = cacheBytes,
                    onCleanupCache = {
                        pipeline.cleanupTemporaryFiles()
                        cacheBytes = pipeline.calculateCacheBytes()
                    }
                )
                MobileTab.Historico -> HistoryScreen(episodes = episodes)
                MobileTab.Ajustes -> SettingsScreen(
                    config = config,
                    ytStatus = ytStatus,
                    hasApiKey = hasApiKey,
                    aiStatusMessage = aiStatusMsg,
                    ytStatusMessage = ytStatusMsg,
                    aiTesting = aiTesting,
                    ytConnecting = ytConnecting,
                    discoveredModels = discoveredModels,
                    onSaveConfig = { next ->
                        repos.saveConfig(next)
                        repos.log(LogLevel.Info, "system", "Ajustes salvos.")
                    },
                    onSaveYoutubeJson = ::saveYoutubeJson,
                    onPickClientJson = { clientJsonPicker.launch(arrayOf("application/json", "*/*")) },
                    onConnectYoutube = ::connectYoutube,
                    onDisconnectYoutube = ::disconnectYoutube,
                    onSaveApiKey = ::saveApiKey,
                    onTestAi = ::testAi,
                    onDiscoverModels = ::discoverModels,
                    onReopenWizard = { showWizard = true }
                )
            }
        }
    }
}
