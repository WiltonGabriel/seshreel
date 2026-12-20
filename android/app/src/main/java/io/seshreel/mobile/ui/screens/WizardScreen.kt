package io.seshreel.mobile.ui.screens

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.HelpOutline
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.CloudUpload
import androidx.compose.material.icons.rounded.HelpOutline
import androidx.compose.material.icons.rounded.VideoLibrary
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.seshreel.mobile.domain.AppConfig
import io.seshreel.mobile.domain.EditingPreset
import io.seshreel.mobile.domain.ThumbnailStyle
import io.seshreel.mobile.domain.YoutubeAuthStatus
import io.seshreel.mobile.domain.YoutubePrivacy
import io.seshreel.mobile.ui.components.YoutubeTutorialDialog
import io.seshreel.mobile.ui.theme.SrColors

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun WizardScreen(
    config: AppConfig,
    ytStatus: YoutubeAuthStatus,
    hasApiKey: Boolean,
    aiStatusMessage: String?,
    ytStatusMessage: String? = null,
    aiTesting: Boolean,
    ytConnecting: Boolean,
    discoveredModels: List<String>,
    onSaveYoutubeJson: (String) -> Boolean,
    onPickClientJson: () -> Unit,
    onConnectYoutube: () -> Unit,
    onSaveApiKey: (String) -> Unit,
    onTestAi: (String, String) -> Unit,
    onDiscoverModels: (String) -> Unit,
    onFinish: (AppConfig) -> Unit,
    onSkip: () -> Unit
) {
    var step by remember { mutableIntStateOf(0) }
    var draft by remember(config) { mutableStateOf(config) }
    var clientJson by remember { mutableStateOf("") }
    var apiKeyInput by remember { mutableStateOf("") }
    var ytFeedback by remember { mutableStateOf<String?>(null) }
    var showTutorial by remember { mutableStateOf(false) }

    val scheme = MaterialTheme.colorScheme
    val stepTitles = listOf("Início", "YouTube", "IA", "Estilo")
    val scrollState = rememberScrollState()

    LaunchedEffect(step) {
        scrollState.scrollTo(0)
    }

    BackHandler(enabled = step > 0) {
        step -= 1
    }

    if (showTutorial) {
        YoutubeTutorialDialog(onDismiss = { showTutorial = false })
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 20.dp, vertical = 16.dp)
    ) {
        // Top bar
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(
                text = "SeshReel",
                fontSize = 20.sp,
                fontWeight = FontWeight.Bold,
                color = scheme.onBackground
            )
            TextButton(onClick = onSkip) {
                Text("Pular", color = scheme.onSurfaceVariant)
            }
        }

        // Step indicator pills
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            stepTitles.forEachIndexed { idx, label ->
                val active = idx == step
                val done = idx < step
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(10.dp))
                        .background(
                            when {
                                active -> SrColors.Indigo
                                done -> SrColors.SuccessSoft
                                else -> scheme.surfaceVariant
                            }
                        )
                        .clickable { step = idx }
                        .padding(vertical = 8.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = "${idx + 1}. $label",
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = when {
                            active -> Color.White
                            done -> SrColors.Success
                            else -> scheme.onSurfaceVariant
                        }
                    )
                }
            }
        }

        // Scrollable content
        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(scrollState),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Spacer(Modifier.height(4.dp))
            when (step) {
                0 -> {
                    Text(
                        "Configuração rápida",
                        fontSize = 24.sp,
                        fontWeight = FontWeight.Bold,
                        color = scheme.onBackground
                    )
                    Text(
                        "Configure uma única vez. Depois, para publicar um vídeo, basta abrir o app e tocar em Escolher vídeo da galeria.",
                        fontSize = 14.sp,
                        color = scheme.onSurfaceVariant
                    )
                    WizardFeatureCard(
                        icon = Icons.Rounded.VideoLibrary,
                        title = "1. Envie ou compartilhe do celular",
                        desc = "Funciona direto pela galeria ou pelo botão Compartilhar do Android."
                    )
                    WizardFeatureCard(
                        icon = Icons.Rounded.AutoAwesome,
                        title = "2. Edição e capa profissional",
                        desc = "Edita o vídeo no próprio aparelho e cria título, descrição e capa institucional com IA."
                    )
                    WizardFeatureCard(
                        icon = Icons.Rounded.CloudUpload,
                        title = "3. Upload seguro no YouTube",
                        desc = "Publica sempre como Privado ou Não listado (nunca vai público por acidente)."
                    )
                }

                1 -> {
                    Text(
                        "Conectar YouTube",
                        fontSize = 22.sp,
                        fontWeight = FontWeight.Bold
                    )
                    Text(
                        "Importe o client_secret.json do Google Cloud e conecte o canal que vai receber os vídeos.",
                        fontSize = 13.sp,
                        color = scheme.onSurfaceVariant
                    )
                    OutlinedButton(onClick = { showTutorial = true }) {
                        Icon(Icons.AutoMirrored.Rounded.HelpOutline, null, Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Ver tutorial passo a passo")
                    }

                    if (ytStatus.connected) {
                        Card(
                            colors = CardDefaults.cardColors(containerColor = SrColors.SuccessSoft),
                            shape = RoundedCornerShape(14.dp)
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(14.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp)
                            ) {
                                Icon(Icons.Rounded.CheckCircle, null, tint = SrColors.Success)
                                Text(
                                    "Canal conectado: ${ytStatus.channelTitle ?: "YouTube"}",
                                    fontWeight = FontWeight.SemiBold,
                                    color = SrColors.Success
                                )
                            }
                        }
                    }

                    OutlinedTextField(
                        value = clientJson,
                        onValueChange = { clientJson = it },
                        label = { Text("Cole o client_secret.json") },
                        minLines = 3,
                        maxLines = 5,
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth()
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(onClick = onPickClientJson, modifier = Modifier.weight(1f)) {
                            Text("Escolher arquivo", fontSize = 12.sp)
                        }
                        Button(
                            onClick = {
                                val ok = onSaveYoutubeJson(clientJson)
                                ytFeedback = if (ok) "Credenciais salvas!" else "JSON inválido."
                                if (ok) clientJson = ""
                            },
                            enabled = clientJson.isNotBlank(),
                            modifier = Modifier.weight(1f)
                        ) {
                            Text("Salvar credenciais", fontSize = 12.sp)
                        }
                    }
                    val combinedYtMsg = ytFeedback ?: ytStatusMessage
                    if (!combinedYtMsg.isNullOrBlank()) {
                        Text(combinedYtMsg, fontSize = 12.sp, color = scheme.onSurfaceVariant)
                    }
                    Button(
                        onClick = onConnectYoutube,
                        enabled = ytStatus.configured && !ytConnecting,
                        colors = ButtonDefaults.buttonColors(containerColor = SrColors.Indigo),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(if (ytConnecting) "Aguardando login…" else "Conectar conta Google")
                    }

                    Text("Privacidade padrão", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        YoutubePrivacy.entries.forEach { p ->
                            FilterChip(
                                selected = draft.youtubePrivacy == p,
                                onClick = { draft = draft.copy(youtubePrivacy = p) },
                                label = { Text(p.labelPt, fontSize = 12.sp) }
                            )
                        }
                    }
                }

                2 -> {
                    Text(
                        "IA (Gemini API)",
                        fontSize = 22.sp,
                        fontWeight = FontWeight.Bold
                    )
                    Text(
                        "Use a chave gratuita do Google AI Studio para criar títulos, descrições e capas automáticas.",
                        fontSize = 13.sp,
                        color = scheme.onSurfaceVariant
                    )
                    OutlinedTextField(
                        value = apiKeyInput,
                        onValueChange = { apiKeyInput = it },
                        label = { Text(if (hasApiKey) "Chave salva (cole para trocar)" else "Chave da API Gemini") },
                        visualTransformation = PasswordVisualTransformation(),
                        singleLine = true,
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth()
                    )
                    OutlinedTextField(
                        value = draft.geminiModel,
                        onValueChange = { draft = draft.copy(geminiModel = it) },
                        label = { Text("Modelo") },
                        singleLine = true,
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth()
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(
                            onClick = {
                                if (apiKeyInput.isNotBlank()) onSaveApiKey(apiKeyInput)
                                onDiscoverModels(apiKeyInput)
                            },
                            modifier = Modifier.weight(1f)
                        ) {
                            Text("Descobrir modelos", fontSize = 12.sp)
                        }
                        Button(
                            onClick = {
                                if (apiKeyInput.isNotBlank()) onSaveApiKey(apiKeyInput)
                                onTestAi(apiKeyInput, draft.geminiModel)
                            },
                            enabled = !aiTesting,
                            modifier = Modifier.weight(1f)
                        ) {
                            Text(if (aiTesting) "Testando…" else "Testar IA", fontSize = 12.sp)
                        }
                    }
                    if (discoveredModels.isNotEmpty()) {
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            discoveredModels.take(6).forEach { m ->
                                FilterChip(
                                    selected = draft.geminiModel == m,
                                    onClick = { draft = draft.copy(geminiModel = m) },
                                    label = { Text(m, fontSize = 11.sp) }
                                )
                            }
                        }
                    }
                    if (!aiStatusMessage.isNullOrBlank()) {
                        Text(aiStatusMessage, fontSize = 12.sp, color = scheme.onSurfaceVariant)
                    }
                }

                3 -> {
                    Text(
                        "Estilo e revisão",
                        fontSize = 22.sp,
                        fontWeight = FontWeight.Bold
                    )
                    Text("Estilo de capa padrão", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        ThumbnailStyle.entries.forEach { st ->
                            FilterChip(
                                selected = draft.thumbnailStyle == st,
                                onClick = { draft = draft.copy(thumbnailStyle = st) },
                                label = { Text(st.labelPt, fontSize = 12.sp) }
                            )
                        }
                    }

                    Text("Cor institucional da capa", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                    val presets = listOf("#1E3A8A" to "Azul", "#065F46" to "Verde", "#881337" to "Vinho", "#1E293B" to "Grafite")
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        presets.forEach { (hex, label) ->
                            val selected = draft.accentColorHex.equals(hex, ignoreCase = true)
                            Column(
                                horizontalAlignment = Alignment.CenterHorizontally,
                                modifier = Modifier.clickable { draft = draft.copy(accentColorHex = hex) }
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(38.dp)
                                        .clip(CircleShape)
                                        .background(Color(android.graphics.Color.parseColor(hex)))
                                        .padding(2.dp),
                                    contentAlignment = Alignment.Center
                                ) {
                                    if (selected) {
                                        Icon(Icons.Rounded.CheckCircle, null, tint = Color.White, modifier = Modifier.size(20.dp))
                                    }
                                }
                                Text(label, fontSize = 11.sp, color = scheme.onSurfaceVariant)
                            }
                        }
                    }

                    OutlinedTextField(
                        value = draft.editorialSublabel,
                        onValueChange = { draft = draft.copy(editorialSublabel = it) },
                        label = { Text("Selo da capa (opcional)") },
                        placeholder = { Text("Ex.: VEREADOR · MANDATO") },
                        singleLine = true,
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth()
                    )

                    Text("Edição padrão no celular", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        EditingPreset.entries.forEach { p ->
                            FilterChip(
                                selected = draft.editingPreset == p,
                                onClick = { draft = draft.copy(editingPreset = p) },
                                label = { Text(p.labelPt, fontSize = 12.sp) }
                            )
                        }
                    }

                    Card(
                        shape = RoundedCornerShape(14.dp),
                        colors = CardDefaults.cardColors(containerColor = scheme.surfaceVariant.copy(alpha = 0.6f))
                    ) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Text("Resumo", fontWeight = FontWeight.Bold, fontSize = 13.sp)
                            Text("YouTube: ${if (ytStatus.connected) ytStatus.channelTitle ?: "Conectado" else "Pendente"} (${draft.youtubePrivacy.labelPt})", fontSize = 12.sp)
                            Text("IA Gemini: ${if (hasApiKey || apiKeyInput.isNotBlank()) draft.geminiModel else "Pendente"}", fontSize = 12.sp)
                            Text("Capa: ${draft.thumbnailStyle.labelPt} | Edição: ${draft.editingPreset.labelPt}", fontSize = 12.sp)
                        }
                    }
                }
            }
            Spacer(Modifier.height(12.dp))
        }

        // Bottom nav buttons
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            if (step > 0) {
                OutlinedButton(
                    onClick = { step -= 1 },
                    shape = RoundedCornerShape(16.dp),
                    modifier = Modifier
                        .weight(1f)
                        .height(50.dp)
                ) {
                    Text("Voltar")
                }
            }
            Button(
                onClick = {
                    if (step < 3) {
                        if (step == 2 && apiKeyInput.isNotBlank()) onSaveApiKey(apiKeyInput)
                        step += 1
                    } else {
                        if (apiKeyInput.isNotBlank()) onSaveApiKey(apiKeyInput)
                        onFinish(draft.copy(wizardCompleted = true))
                    }
                },
                shape = RoundedCornerShape(16.dp),
                colors = ButtonDefaults.buttonColors(containerColor = SrColors.Indigo),
                modifier = Modifier
                    .weight(1f)
                    .height(50.dp)
            ) {
                Text(if (step < 3) "Continuar" else "Concluir", fontWeight = FontWeight.SemiBold)
            }
        }
    }
}

@Composable
private fun WizardFeatureCard(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    title: String,
    desc: String
) {
    val scheme = MaterialTheme.colorScheme
    Card(
        shape = RoundedCornerShape(18.dp),
        colors = CardDefaults.cardColors(containerColor = scheme.surface),
        border = BorderStroke(1.dp, scheme.outline)
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(SrColors.IndigoSoft),
                contentAlignment = Alignment.Center
            ) {
                Icon(icon, contentDescription = null, tint = SrColors.Indigo)
            }
            Column(modifier = Modifier.weight(1f)) {
                Text(title, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                Text(desc, fontSize = 12.sp, color = scheme.onSurfaceVariant)
            }
        }
    }
}
