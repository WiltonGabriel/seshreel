package io.seshreel.mobile.ui.components

import androidx.compose.animation.AnimatedVisibility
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
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.CloudUpload
import androidx.compose.material.icons.rounded.ExpandLess
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.Image
import androidx.compose.material.icons.rounded.RocketLaunch
import androidx.compose.material.icons.rounded.SaveAlt
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material.icons.rounded.VideoLibrary
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.seshreel.mobile.domain.AppConfig
import io.seshreel.mobile.domain.Project
import io.seshreel.mobile.domain.UploadOptions
import io.seshreel.mobile.domain.UploadProcessingMode
import io.seshreel.mobile.domain.VideoFormatOverride
import io.seshreel.mobile.domain.YoutubePrivacy
import io.seshreel.mobile.ui.theme.SrColors

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun UploadHubCard(
    config: AppConfig,
    projects: List<Project>,
    options: UploadOptions,
    pendingSharedCount: Int,
    onOptionsChange: (UploadOptions) -> Unit,
    onPickVideos: () -> Unit,
    onPickCustomThumbnail: () -> Unit,
    onProcessShared: () -> Unit,
    onClearShared: () -> Unit
) {
    var showAdvanced by remember { mutableStateOf(false) }
    var projectMenuOpen by remember { mutableStateOf(false) }
    var thumbMode by remember(options.skipThumbnail, options.customThumbnailUri) {
        mutableStateOf(
            when {
                options.skipThumbnail -> "none"
                !options.customThumbnailUri.isNullOrBlank() -> "custom"
                else -> "auto"
            }
        )
    }

    val selectedProject = projects.firstOrNull { it.id == options.projectId } ?: projects.firstOrNull()
    val scheme = MaterialTheme.colorScheme

    Card(
        shape = RoundedCornerShape(26.dp),
        colors = CardDefaults.cardColors(containerColor = scheme.surface),
        border = BorderStroke(1.dp, scheme.outline),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(
            modifier = Modifier
                .background(
                    Brush.linearGradient(
                        listOf(
                            SrColors.Indigo.copy(alpha = 0.14f),
                            scheme.surface
                        )
                    )
                )
                .padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            // Header
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Box(
                    modifier = Modifier
                        .size(46.dp)
                        .clip(RoundedCornerShape(14.dp))
                        .background(SrColors.IndigoSoft),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        imageVector = Icons.Rounded.CloudUpload,
                        contentDescription = null,
                        tint = SrColors.Indigo,
                        modifier = Modifier.size(25.dp)
                    )
                }
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Central de Upload",
                        fontSize = 20.sp,
                        fontWeight = FontWeight.Bold,
                        color = scheme.onSurface
                    )
                    Text(
                        text = "Escolha um vídeo do celular. O app faz o resto sozinho.",
                        fontSize = 12.sp,
                        color = scheme.onSurfaceVariant
                    )
                }
            }

            // Shared videos banner (when user shared directly from Camera / Gallery)
            if (pendingSharedCount > 0) {
                Card(
                    shape = RoundedCornerShape(16.dp),
                    colors = CardDefaults.cardColors(containerColor = SrColors.SuccessSoft)
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = if (pendingSharedCount == 1) "1 vídeo recebido" else "$pendingSharedCount vídeos recebidos",
                                fontWeight = FontWeight.SemiBold,
                                fontSize = 13.sp,
                                color = SrColors.Success
                            )
                            Text(
                                text = "Confira o modo abaixo e toque em Enviar",
                                fontSize = 11.sp,
                                color = scheme.onSurfaceVariant
                            )
                        }
                        Row {
                            TextButton(onClick = onClearShared) {
                                Text("Limpar", fontSize = 12.sp)
                            }
                            Button(
                                onClick = onProcessShared,
                                colors = ButtonDefaults.buttonColors(containerColor = SrColors.Success)
                            ) {
                                Text("Enviar", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                }
            }

            // Big friendly primary action button
            Button(
                onClick = onPickVideos,
                shape = RoundedCornerShape(18.dp),
                colors = ButtonDefaults.buttonColors(containerColor = SrColors.Indigo),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(54.dp)
            ) {
                Icon(Icons.Rounded.VideoLibrary, contentDescription = null, modifier = Modifier.size(20.dp))
                Spacer(Modifier.width(10.dp))
                Text(
                    text = "Escolher vídeo da galeria",
                    fontSize = 15.sp,
                    fontWeight = FontWeight.SemiBold
                )
            }

            // 3 simple processing mode choices in a crisp single-row segmented grid
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                UploadProcessingMode.entries.forEach { mode ->
                    val selected = options.uploadMode == mode
                    val icon = when (mode) {
                        UploadProcessingMode.Raw -> Icons.Rounded.AutoAwesome
                        UploadProcessingMode.Ready -> Icons.Rounded.RocketLaunch
                        UploadProcessingMode.EditOnly -> Icons.Rounded.SaveAlt
                    }
                    Card(
                        shape = RoundedCornerShape(14.dp),
                        colors = CardDefaults.cardColors(
                            containerColor = if (selected) SrColors.IndigoSoft else scheme.surfaceVariant.copy(alpha = 0.45f)
                        ),
                        border = BorderStroke(
                            width = 1.dp,
                            color = if (selected) SrColors.Indigo else scheme.outline
                        ),
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(14.dp))
                            .clickable { onOptionsChange(options.copy(uploadMode = mode)) }
                    ) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 4.dp, vertical = 12.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(5.dp)
                        ) {
                            Icon(
                                icon,
                                contentDescription = null,
                                tint = if (selected) SrColors.Indigo else scheme.onSurfaceVariant,
                                modifier = Modifier.size(18.dp)
                            )
                            Text(
                                text = mode.labelPt,
                                fontSize = 11.sp,
                                maxLines = 1,
                                fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                                color = if (selected) scheme.onSurface else scheme.onSurfaceVariant
                            )
                        }
                    }
                }
            }

            // Short friendly context / title input
            if (options.useAi) {
                OutlinedTextField(
                    value = options.userContext,
                    onValueChange = { onOptionsChange(options.copy(userContext = it)) },
                    label = { Text("Assunto do vídeo (opcional)") },
                    placeholder = { Text("Ex.: Vistoria da rua do bairro Centro") },
                    singleLine = true,
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth()
                )
            } else {
                OutlinedTextField(
                    value = options.customTitle,
                    onValueChange = { onOptionsChange(options.copy(customTitle = it)) },
                    label = { Text("Título do vídeo (opcional)") },
                    placeholder = { Text("Deixe em branco para usar o nome do projeto") },
                    singleLine = true,
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth()
                )
            }

            // Format chips + Advanced options toggle
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    VideoFormatOverride.entries.forEach { fmt ->
                        FilterChip(
                            selected = options.videoFormat == fmt,
                            onClick = { onOptionsChange(options.copy(videoFormat = fmt)) },
                            label = {
                                Text(
                                    when (fmt) {
                                        VideoFormatOverride.Auto -> "Auto"
                                        VideoFormatOverride.Short -> "Curto"
                                        VideoFormatOverride.Long -> "Longo"
                                    },
                                    fontSize = 11.sp
                                )
                            }
                        )
                    }
                }

                TextButton(onClick = { showAdvanced = !showAdvanced }) {
                    Icon(Icons.Rounded.Tune, contentDescription = null, modifier = Modifier.size(15.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Opções", fontSize = 12.sp)
                    Icon(
                        if (showAdvanced) Icons.Rounded.ExpandLess else Icons.Rounded.ExpandMore,
                        contentDescription = null,
                        modifier = Modifier.size(16.dp)
                    )
                }
            }

            AnimatedVisibility(visible = showAdvanced) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(16.dp))
                        .background(scheme.surfaceVariant.copy(alpha = 0.6f))
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    // Project selector
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Column {
                            Text("Projeto / Playlist", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                            Text(
                                selectedProject?.name ?: "Publicações",
                                fontSize = 11.sp,
                                color = scheme.onSurfaceVariant
                            )
                        }
                        Box {
                            OutlinedButton(onClick = { projectMenuOpen = true }) {
                                Icon(Icons.Rounded.FolderOpen, contentDescription = null, modifier = Modifier.size(15.dp))
                                Spacer(Modifier.width(6.dp))
                                Text("Trocar", fontSize = 12.sp)
                            }
                            DropdownMenu(
                                expanded = projectMenuOpen,
                                onDismissRequest = { projectMenuOpen = false }
                            ) {
                                projects.forEach { proj ->
                                    DropdownMenuItem(
                                        text = { Text(proj.name) },
                                        onClick = {
                                            onOptionsChange(options.copy(projectId = proj.id))
                                            projectMenuOpen = false
                                        }
                                    )
                                }
                            }
                        }
                    }

                    // Use AI toggle
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text("Usar IA (título e capa)", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                            Text(
                                "Desligue se já tiver título pronto",
                                fontSize = 11.sp,
                                color = scheme.onSurfaceVariant
                            )
                        }
                        Switch(
                            checked = options.useAi,
                            onCheckedChange = { onOptionsChange(options.copy(useAi = it)) }
                        )
                    }

                    // Thumbnail options
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text("Capa (Thumbnail)", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            FilterChip(
                                selected = thumbMode == "auto",
                                onClick = {
                                    thumbMode = "auto"
                                    onOptionsChange(options.copy(skipThumbnail = false, customThumbnailUri = null))
                                },
                                label = { Text("Automática", fontSize = 11.sp) }
                            )
                            FilterChip(
                                selected = thumbMode == "custom",
                                onClick = { onPickCustomThumbnail() },
                                label = { Text("Imagem pronta", fontSize = 11.sp) },
                                leadingIcon = { Icon(Icons.Rounded.Image, null, Modifier.size(14.dp)) }
                            )
                            FilterChip(
                                selected = thumbMode == "none",
                                onClick = {
                                    thumbMode = "none"
                                    onOptionsChange(options.copy(skipThumbnail = true, customThumbnailUri = null))
                                },
                                label = { Text("Sem capa", fontSize = 11.sp) }
                            )
                        }
                    }

                    if (options.uploadMode != UploadProcessingMode.EditOnly) {
                        // Privacy override (strictly Private or Unlisted)
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text("Privacidade no YouTube", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                FilterChip(
                                    selected = options.privacyOverride == null,
                                    onClick = { onOptionsChange(options.copy(privacyOverride = null)) },
                                    label = {
                                        Text(
                                            "Padrão (${if (config.youtubePrivacy == YoutubePrivacy.Unlisted) "Não listado" else "Privado"})",
                                            fontSize = 11.sp
                                        )
                                    }
                                )
                                FilterChip(
                                    selected = options.privacyOverride == YoutubePrivacy.Private,
                                    onClick = { onOptionsChange(options.copy(privacyOverride = YoutubePrivacy.Private)) },
                                    label = { Text("Privado", fontSize = 11.sp) }
                                )
                                FilterChip(
                                    selected = options.privacyOverride == YoutubePrivacy.Unlisted,
                                    onClick = { onOptionsChange(options.copy(privacyOverride = YoutubePrivacy.Unlisted)) },
                                    label = { Text("Não listado", fontSize = 11.sp) }
                                )
                            }
                        }

                        // Review before publish toggle
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text("Revisar antes de publicar", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                                Text(
                                    "Mostra título e capa antes do envio",
                                    fontSize = 11.sp,
                                    color = scheme.onSurfaceVariant
                                )
                            }
                            Switch(
                                checked = options.reviewBeforePublish ?: config.reviewBeforePublish,
                                onCheckedChange = { onOptionsChange(options.copy(reviewBeforePublish = it)) }
                            )
                        }
                    }
                }
            }
        }
    }
}
