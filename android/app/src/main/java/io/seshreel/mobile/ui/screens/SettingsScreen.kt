package io.seshreel.mobile.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.HelpOutline
import androidx.compose.material.icons.rounded.AutoFixHigh
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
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
import io.seshreel.mobile.domain.DefaultPrompts
import io.seshreel.mobile.domain.EditingPreset
import io.seshreel.mobile.domain.ThemePreference
import io.seshreel.mobile.domain.ThumbnailStyle
import io.seshreel.mobile.domain.YoutubeAuthStatus
import io.seshreel.mobile.domain.YoutubePrivacy
import io.seshreel.mobile.ui.components.YoutubeTutorialDialog
import io.seshreel.mobile.ui.theme.SrColors

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SettingsScreen(
    config: AppConfig,
    ytStatus: YoutubeAuthStatus,
    hasApiKey: Boolean,
    aiStatusMessage: String?,
    ytStatusMessage: String? = null,
    aiTesting: Boolean,
    ytConnecting: Boolean,
    discoveredModels: List<String>,
    onSaveConfig: (AppConfig) -> Unit,
    onSaveYoutubeJson: (String) -> Boolean,
    onPickClientJson: () -> Unit,
    onConnectYoutube: () -> Unit,
    onDisconnectYoutube: () -> Unit,
    onSaveApiKey: (String) -> Unit,
    onTestAi: (String, String) -> Unit,
    onDiscoverModels: (String) -> Unit,
    onReopenWizard: () -> Unit
) {
    var draft by remember(config) { mutableStateOf(config) }
    var clientJson by remember { mutableStateOf("") }
    var apiKeyInput by remember { mutableStateOf("") }
    var savedNotice by remember { mutableStateOf<String?>(null) }
    var showTutorial by remember { mutableStateOf(false) }

    if (showTutorial) {
        YoutubeTutorialDialog(onDismiss = { showTutorial = false })
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Ajustes", fontSize = 24.sp, fontWeight = FontWeight.Bold)
                TextButton(onClick = onReopenWizard) {
                    Icon(Icons.Rounded.AutoFixHigh, null, Modifier.size(16.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Assistente")
                }
            }
        }

        // YouTube Section
        item {
            SettingsCard("YouTube") {
                if (ytStatus.connected) {
                    Text(
                        "Conectado: ${ytStatus.channelTitle ?: "YouTube"}",
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = SrColors.Success
                    )
                    OutlinedButton(onClick = onDisconnectYoutube) { Text("Desconectar conta") }
                } else {
                    Text(
                        if (ytStatus.configured) "Credenciais salvas — falta conectar a conta Google."
                        else "Importe o client_secret.json para habilitar uploads automáticos.",
                        fontSize = 12.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                OutlinedButton(onClick = { showTutorial = true }) {
                    Icon(Icons.AutoMirrored.Rounded.HelpOutline, null, Modifier.size(15.dp))
                    Spacer(Modifier.width(6.dp))
                    Text("Ver tutorial Google Cloud", fontSize = 12.sp)
                }

                OutlinedTextField(
                    value = clientJson,
                    onValueChange = { clientJson = it },
                    label = { Text("client_secret.json") },
                    minLines = 2,
                    maxLines = 4,
                    modifier = Modifier.fillMaxWidth()
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = onPickClientJson, modifier = Modifier.weight(1f)) {
                        Text("Importar JSON", fontSize = 12.sp)
                    }
                    Button(
                        onClick = {
                            val ok = onSaveYoutubeJson(clientJson)
                            savedNotice = if (ok) "Credenciais salvas!" else "JSON inválido."
                            if (ok) clientJson = ""
                        },
                        enabled = clientJson.isNotBlank(),
                        modifier = Modifier.weight(1f)
                    ) {
                        Text("Salvar JSON", fontSize = 12.sp)
                    }
                }
                if (!ytStatus.connected) {
                    Button(
                        onClick = onConnectYoutube,
                        enabled = ytStatus.configured && !ytConnecting,
                        colors = ButtonDefaults.buttonColors(containerColor = SrColors.Indigo),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(if (ytConnecting) "Aguardando login…" else "Conectar conta Google")
                    }
                }
                if (!ytStatusMessage.isNullOrBlank()) {
                    Text(
                        ytStatusMessage,
                        fontSize = 12.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                Text("Privacidade padrão", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    YoutubePrivacy.entries.forEach { p ->
                        FilterChip(
                            selected = draft.youtubePrivacy == p,
                            onClick = { draft = draft.copy(youtubePrivacy = p) },
                            label = { Text(p.labelPt, fontSize = 11.sp) }
                        )
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Playlist automática por projeto", fontSize = 13.sp)
                    Switch(
                        checked = draft.youtubeAutoPlaylist,
                        onCheckedChange = { draft = draft.copy(youtubeAutoPlaylist = it) }
                    )
                }
            }
        }

        // Gemini AI Section
        item {
            SettingsCard("IA (Gemini API)") {
                OutlinedTextField(
                    value = apiKeyInput,
                    onValueChange = { apiKeyInput = it },
                    label = { Text(if (hasApiKey) "Chave salva (cole para trocar)" else "Chave API Gemini") },
                    visualTransformation = PasswordVisualTransformation(),
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                OutlinedTextField(
                    value = draft.geminiModel,
                    onValueChange = { draft = draft.copy(geminiModel = it) },
                    label = { Text("Modelo de texto/visão") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(
                        onClick = {
                            if (apiKeyInput.isNotBlank()) onSaveApiKey(apiKeyInput)
                            onDiscoverModels(apiKeyInput)
                        },
                        modifier = Modifier.weight(1f)
                    ) { Text("Descobrir modelos", fontSize = 12.sp) }
                    Button(
                        onClick = {
                            if (apiKeyInput.isNotBlank()) onSaveApiKey(apiKeyInput)
                            onTestAi(apiKeyInput, draft.geminiModel)
                        },
                        enabled = !aiTesting,
                        modifier = Modifier.weight(1f)
                    ) { Text(if (aiTesting) "Testando…" else "Testar IA", fontSize = 12.sp) }
                }
                if (discoveredModels.isNotEmpty()) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        discoveredModels.take(8).forEach { m ->
                            FilterChip(
                                selected = draft.geminiModel == m,
                                onClick = { draft = draft.copy(geminiModel = m) },
                                label = { Text(m, fontSize = 11.sp) }
                            )
                        }
                    }
                }
                if (!aiStatusMessage.isNullOrBlank()) {
                    Text(aiStatusMessage, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }

        // Studio (Editing + Shorts + Thumbnail)
        item {
            SettingsCard("Estúdio (Edição, Shorts e Capa)") {
                Text("Edição padrão", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    EditingPreset.entries.forEach { p ->
                        FilterChip(
                            selected = draft.editingPreset == p,
                            onClick = { draft = draft.copy(editingPreset = p) },
                            label = { Text(p.labelPt, fontSize = 11.sp) }
                        )
                    }
                }

                Text("Estilo de capa padrão", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    ThumbnailStyle.entries.forEach { s ->
                        FilterChip(
                            selected = draft.thumbnailStyle == s,
                            onClick = { draft = draft.copy(thumbnailStyle = s) },
                            label = { Text(s.labelPt, fontSize = 11.sp) }
                        )
                    }
                }

                Text("Cor institucional", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                val colors = listOf("#1E3A8A" to "Azul", "#065F46" to "Verde", "#881337" to "Vinho", "#1E293B" to "Grafite")
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    colors.forEach { (hex, label) ->
                        val selected = draft.accentColorHex.equals(hex, ignoreCase = true)
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            modifier = Modifier.clickable { draft = draft.copy(accentColorHex = hex) }
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(34.dp)
                                    .clip(CircleShape)
                                    .background(Color(android.graphics.Color.parseColor(hex))),
                                contentAlignment = Alignment.Center
                            ) {
                                if (selected) Icon(Icons.Rounded.CheckCircle, null, tint = Color.White, modifier = Modifier.size(18.dp))
                            }
                            Text(label, fontSize = 10.sp)
                        }
                    }
                }

                OutlinedTextField(
                    value = draft.editorialSublabel,
                    onValueChange = { draft = draft.copy(editorialSublabel = it) },
                    label = { Text("Selo da capa (Editorial)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Detectar Shorts automaticamente", fontSize = 13.sp)
                    Switch(
                        checked = draft.autoDetectShorts,
                        onCheckedChange = { draft = draft.copy(autoDetectShorts = it) }
                    )
                }

                var shortMaxText by remember(draft.shortMaxDurationSecs) {
                    mutableStateOf(draft.shortMaxDurationSecs.toString())
                }
                OutlinedTextField(
                    value = shortMaxText,
                    onValueChange = { raw ->
                        val digits = raw.filter { it.isDigit() }.take(3)
                        shortMaxText = digits
                        digits.toIntOrNull()?.let { parsed ->
                            if (parsed in 15..300) {
                                draft = draft.copy(shortMaxDurationSecs = parsed)
                            }
                        }
                    },
                    label = { Text("Limite máximo de Shorts (15–300s)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
            }
        }

        // Editable System Prompts
        item {
            SettingsCard("Prompts da IA (editáveis)") {
                OutlinedTextField(
                    value = draft.metadataPrompt,
                    onValueChange = { draft = draft.copy(metadataPrompt = it) },
                    label = { Text("Prompt de título e descrição") },
                    minLines = 3,
                    maxLines = 6,
                    modifier = Modifier.fillMaxWidth()
                )
                OutlinedTextField(
                    value = draft.editPrompt,
                    onValueChange = { draft = draft.copy(editPrompt = it) },
                    label = { Text("Prompt de edição (cortes)") },
                    minLines = 2,
                    maxLines = 5,
                    modifier = Modifier.fillMaxWidth()
                )
                OutlinedTextField(
                    value = draft.thumbnailPrompt,
                    onValueChange = { draft = draft.copy(thumbnailPrompt = it) },
                    label = { Text("Prompt de capa IA") },
                    minLines = 2,
                    maxLines = 5,
                    modifier = Modifier.fillMaxWidth()
                )
                TextButton(onClick = {
                    draft = draft.copy(
                        metadataPrompt = DefaultPrompts.METADATA_PROMPT,
                        editPrompt = DefaultPrompts.EDIT_PROMPT,
                        thumbnailPrompt = DefaultPrompts.THUMBNAIL_PROMPT
                    )
                }) {
                    Text("Restaurar prompts padrão")
                }
            }
        }

        // Rules & Theme
        item {
            SettingsCard("Regras e aparência") {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Revisar antes de publicar", fontSize = 13.sp)
                    Switch(
                        checked = draft.reviewBeforePublish,
                        onCheckedChange = { draft = draft.copy(reviewBeforePublish = it) }
                    )
                }

                Text("Tema", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    ThemePreference.entries.forEach { tp ->
                        FilterChip(
                            selected = draft.theme == tp,
                            onClick = { draft = draft.copy(theme = tp) },
                            label = { Text(tp.labelPt, fontSize = 12.sp) }
                        )
                    }
                }
            }
        }

        item {
            Button(
                onClick = {
                    if (apiKeyInput.isNotBlank()) {
                        onSaveApiKey(apiKeyInput)
                        apiKeyInput = ""
                    }
                    onSaveConfig(draft)
                    savedNotice = "Ajustes salvos!"
                },
                colors = ButtonDefaults.buttonColors(containerColor = SrColors.Indigo),
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp)
            ) {
                Text("Salvar ajustes", fontWeight = FontWeight.Bold, fontSize = 15.sp)
            }
            if (savedNotice != null) {
                Text(
                    savedNotice!!,
                    color = SrColors.Success,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(top = 8.dp)
                )
            }
            Spacer(Modifier.height(18.dp))
        }
    }
}

@Composable
private fun SettingsCard(
    title: String,
    content: @Composable () -> Unit
) {
    val scheme = MaterialTheme.colorScheme
    Card(
        shape = RoundedCornerShape(20.dp),
        colors = CardDefaults.cardColors(containerColor = scheme.surface),
        border = BorderStroke(1.dp, scheme.outline),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Text(title, fontSize = 15.sp, fontWeight = FontWeight.Bold)
            content()
        }
    }
}
