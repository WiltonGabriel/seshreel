package io.seshreel.mobile.ui.screens

import android.graphics.BitmapFactory
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.seshreel.mobile.domain.AppConfig
import io.seshreel.mobile.domain.Episode
import io.seshreel.mobile.domain.EpisodeState
import io.seshreel.mobile.domain.Project
import io.seshreel.mobile.domain.UploadOptions
import io.seshreel.mobile.ui.components.CancelEpisodeDialog
import io.seshreel.mobile.ui.components.UploadHubCard
import io.seshreel.mobile.ui.theme.SrColors
import java.io.File

@Composable
fun QueueScreen(
    config: AppConfig,
    projects: List<Project>,
    episodes: List<Episode>,
    options: UploadOptions,
    pendingSharedCount: Int,
    onOptionsChange: (UploadOptions) -> Unit,
    onPickVideos: () -> Unit,
    onPickCustomThumbnail: () -> Unit,
    onProcessShared: () -> Unit,
    onClearShared: () -> Unit,
    onApprove: (String, String, String) -> Unit,
    onRetry: (String, Boolean) -> Unit,
    onCancel: (String, Boolean) -> Unit
) {
    val activeItems = remember(episodes) {
        episodes.filter { it.state != EpisodeState.Done }
    }
    var cancelTarget by remember { mutableStateOf<Episode?>(null) }
    val scheme = MaterialTheme.colorScheme

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        item {
            UploadHubCard(
                config = config,
                projects = projects,
                options = options,
                pendingSharedCount = pendingSharedCount,
                onOptionsChange = onOptionsChange,
                onPickVideos = onPickVideos,
                onPickCustomThumbnail = onPickCustomThumbnail,
                onProcessShared = onProcessShared,
                onClearShared = onClearShared
            )
        }

        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 4.dp, vertical = 2.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    "FILA",
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    color = scheme.onSurfaceVariant,
                    letterSpacing = 1.sp
                )
                Text(
                    "${activeItems.size}",
                    fontSize = 12.sp,
                    color = scheme.onSurfaceVariant
                )
            }
        }

        if (activeItems.isEmpty()) {
            item {
                Card(
                    shape = RoundedCornerShape(18.dp),
                    colors = CardDefaults.cardColors(containerColor = scheme.surface),
                    border = BorderStroke(1.dp, scheme.outline),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier.padding(20.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        Icon(Icons.Rounded.CheckCircle, null, tint = SrColors.Success)
                        Text(
                            "Nenhum vídeo aguardando na fila.",
                            fontSize = 13.sp,
                            color = scheme.onSurfaceVariant
                        )
                    }
                }
            }
        } else {
            items(activeItems, key = { it.id }) { ep ->
                QueueEpisodeCard(
                    episode = ep,
                    onApprove = onApprove,
                    onRetry = onRetry,
                    onRequestCancel = { cancelTarget = ep }
                )
            }
        }

        item { Spacer(Modifier.height(12.dp)) }
    }

    cancelTarget?.let { target ->
        CancelEpisodeDialog(
            episode = target,
            onDismiss = { cancelTarget = null },
            onConfirm = { deleteFiles ->
                onCancel(target.id, deleteFiles)
                cancelTarget = null
            }
        )
    }
}

@Composable
private fun QueueEpisodeCard(
    episode: Episode,
    onApprove: (String, String, String) -> Unit,
    onRetry: (String, Boolean) -> Unit,
    onRequestCancel: () -> Unit
) {
    val scheme = MaterialTheme.colorScheme
    var titleDraft by remember(episode.id, episode.title) { mutableStateOf(episode.title.orEmpty()) }
    var descDraft by remember(episode.id, episode.description) { mutableStateOf(episode.description.orEmpty()) }

    val badgeColor = when (episode.state) {
        EpisodeState.Failed -> SrColors.Error
        EpisodeState.AwaitingReview -> SrColors.Warning
        EpisodeState.Uploading -> SrColors.Indigo
        else -> SrColors.Success
    }
    val badgeBg = when (episode.state) {
        EpisodeState.Failed -> SrColors.ErrorSoft
        EpisodeState.AwaitingReview -> SrColors.WarningSoft
        EpisodeState.Uploading -> SrColors.IndigoSoft
        else -> SrColors.SuccessSoft
    }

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
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        episode.title ?: "${episode.projectName} #${String.format("%02d", episode.episodeNumber)}",
                        fontSize = 15.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 2
                    )
                    Text(
                        "${episode.stepLabel}${if (episode.isShort) " · Curto" else ""}",
                        fontSize = 12.sp,
                        color = scheme.onSurfaceVariant
                    )
                }
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(99.dp))
                            .background(badgeBg)
                            .padding(horizontal = 10.dp, vertical = 4.dp)
                    ) {
                        Text(
                            episode.state.labelPt,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = badgeColor
                        )
                    }
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(99.dp))
                            .background(SrColors.ErrorSoft)
                            .clickable(onClick = onRequestCancel)
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(3.dp)
                    ) {
                        Icon(
                            Icons.Rounded.Close,
                            contentDescription = "Cancelar",
                            tint = SrColors.Error,
                            modifier = Modifier.size(12.dp)
                        )
                        Text(
                            "Cancelar",
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = SrColors.Error
                        )
                    }
                }
            }

            if (episode.state == EpisodeState.Uploading && episode.fileSizeBytes > 0L) {
                val pct = (episode.bytesUploaded.toFloat() / episode.fileSizeBytes.toFloat()).coerceIn(0f, 1f)
                LinearProgressIndicator(
                    progress = { pct },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(7.dp)
                        .clip(RoundedCornerShape(99.dp)),
                    color = SrColors.Indigo
                )
                Text("${(pct * 100).toInt()}%", fontSize = 11.sp, color = scheme.onSurfaceVariant)
            } else if (episode.state == EpisodeState.Processing) {
                LinearProgressIndicator(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(5.dp)
                        .clip(RoundedCornerShape(99.dp)),
                    color = SrColors.Indigo
                )
            }

            if (episode.state == EpisodeState.AwaitingReview) {
                episode.thumbnailPath?.let { path ->
                    val bmp = remember(path) {
                        File(path).takeIf { it.exists() }?.let { BitmapFactory.decodeFile(it.absolutePath) }
                    }
                    if (bmp != null) {
                        Image(
                            bitmap = bmp.asImageBitmap(),
                            contentDescription = "Prévia da capa",
                            contentScale = ContentScale.Crop,
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(160.dp)
                                .clip(RoundedCornerShape(14.dp))
                        )
                    }
                }
                OutlinedTextField(
                    value = titleDraft,
                    onValueChange = { titleDraft = it },
                    label = { Text("Título") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                OutlinedTextField(
                    value = descDraft,
                    onValueChange = { descDraft = it },
                    label = { Text("Descrição") },
                    minLines = 2,
                    maxLines = 4,
                    modifier = Modifier.fillMaxWidth()
                )
                Button(
                    onClick = { onApprove(episode.id, titleDraft, descDraft) },
                    colors = ButtonDefaults.buttonColors(containerColor = SrColors.Indigo),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text("Publicar agora", fontWeight = FontWeight.SemiBold)
                }
            }

            if (episode.state == EpisodeState.Failed) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(SrColors.ErrorSoft)
                        .padding(10.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.Top
                ) {
                    Icon(Icons.Rounded.ErrorOutline, null, tint = SrColors.Error, modifier = Modifier.size(16.dp))
                    Column {
                        Text(episode.errorMessage ?: "Erro desconhecido", fontSize = 12.sp, color = SrColors.Error)
                        if (!episode.errorAction.isNullOrBlank()) {
                            Text(episode.errorAction, fontSize = 11.sp, color = scheme.onSurfaceVariant)
                        }
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(
                        onClick = { onRetry(episode.id, true) },
                        colors = ButtonDefaults.buttonColors(containerColor = SrColors.Indigo),
                        modifier = Modifier.weight(1f)
                    ) {
                        Icon(Icons.Rounded.Refresh, null, Modifier.size(15.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Tentar de novo", fontSize = 12.sp)
                    }
                    OutlinedButton(
                        onClick = { onRetry(episode.id, false) },
                        modifier = Modifier.weight(1f)
                    ) {
                        Text("Sem IA", fontSize = 12.sp)
                    }
                }
            }
        }
    }
}
