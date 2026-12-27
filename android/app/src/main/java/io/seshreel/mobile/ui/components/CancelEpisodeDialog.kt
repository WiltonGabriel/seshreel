package io.seshreel.mobile.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.WarningAmber
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.seshreel.mobile.domain.Episode
import io.seshreel.mobile.ui.theme.SrColors

@Composable
fun CancelEpisodeDialog(
    episode: Episode,
    onDismiss: () -> Unit,
    onConfirm: (Boolean) -> Unit
) {
    val scheme = MaterialTheme.colorScheme
    var deleteFiles by remember(episode.id) { mutableStateOf(false) }

    val displayTitle = episode.title
        ?: "${episode.projectName} #${String.format("%02d", episode.episodeNumber)}"

    AlertDialog(
        onDismissRequest = onDismiss,
        icon = {
            Icon(
                Icons.Rounded.WarningAmber,
                contentDescription = null,
                tint = SrColors.Error,
                modifier = Modifier.size(28.dp)
            )
        },
        title = {
            Text(
                "Você tem certeza que quer cancelar?",
                fontSize = 18.sp,
                fontWeight = FontWeight.Bold
            )
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Text(
                        displayTitle,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Medium,
                        modifier = Modifier.weight(1f, fill = false)
                    )
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(99.dp))
                            .background(scheme.surfaceVariant)
                            .padding(horizontal = 8.dp, vertical = 2.dp)
                    ) {
                        Text(
                            episode.state.labelPt,
                            fontSize = 10.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = scheme.onSurfaceVariant
                        )
                    }
                }

                Surface(
                    shape = RoundedCornerShape(14.dp),
                    color = if (deleteFiles) SrColors.ErrorSoft else scheme.surfaceVariant.copy(alpha = 0.5f),
                    border = BorderStroke(
                        1.dp,
                        if (deleteFiles) SrColors.Error.copy(alpha = 0.5f) else scheme.outline
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(14.dp))
                        .clickable { deleteFiles = !deleteFiles }
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Checkbox(
                            checked = deleteFiles,
                            onCheckedChange = { deleteFiles = it },
                            colors = CheckboxDefaults.colors(
                                checkedColor = SrColors.Error,
                                checkmarkColor = Color.White
                            )
                        )
                        Column(modifier = Modifier.padding(end = 8.dp)) {
                            Text(
                                "Excluir arquivo de vídeo do app também",
                                fontSize = 13.sp,
                                fontWeight = FontWeight.SemiBold
                            )
                            Text(
                                if (deleteFiles) {
                                    "Remove a cópia importada/editada do armazenamento do app."
                                } else {
                                    "Remove da fila, mas mantém a cópia salva no app."
                                },
                                fontSize = 11.sp,
                                color = scheme.onSurfaceVariant
                            )
                        }
                    }
                }

                Text(
                    "Dica: se quiser voltar ou tentar depois, use Pausar em vez de Cancelar.",
                    fontSize = 11.sp,
                    color = scheme.onSurfaceVariant
                )
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Voltar")
            }
        },
        confirmButton = {
            Button(
                onClick = { onConfirm(deleteFiles) },
                colors = ButtonDefaults.buttonColors(
                    containerColor = if (deleteFiles) SrColors.Error else SrColors.Indigo,
                    contentColor = Color.White
                )
            ) {
                if (deleteFiles) {
                    Icon(Icons.Rounded.DeleteOutline, null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Cancelar e excluir", fontSize = 13.sp)
                } else {
                    Text("Confirmar cancelamento", fontSize = 13.sp)
                }
            }
        }
    )
}
