package io.seshreel.mobile.ui.screens

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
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
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.seshreel.mobile.domain.LogEvent
import io.seshreel.mobile.domain.LogLevel
import io.seshreel.mobile.ui.theme.SrColors
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@Composable
fun LogsScreen(
    logs: List<LogEvent>,
    exportDiagnostics: () -> String,
    onClearLogs: () -> Unit,
    onClose: () -> Unit
) {
    val context = LocalContext.current
    var filter by remember { mutableStateOf<LogLevel?>(null) }
    var feedback by remember { mutableStateOf<String?>(null) }
    val filtered = remember(logs, filter) {
        if (filter == null) logs else logs.filter { it.level == filter }
    }
    val timeFmt = remember { SimpleDateFormat("HH:mm:ss", Locale.US) }
    val scheme = MaterialTheme.colorScheme

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(scheme.background)
            .padding(horizontal = 16.dp, vertical = 12.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("Logs e Diagnóstico", fontSize = 20.sp, fontWeight = FontWeight.Bold, color = scheme.onBackground)
            IconButton(onClick = onClose) {
                Icon(Icons.Rounded.Close, contentDescription = "Fechar", tint = scheme.onBackground)
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            OutlinedButton(
                onClick = {
                    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                    cm.setPrimaryClip(ClipData.newPlainText("SeshReel Diagnostics", exportDiagnostics()))
                    feedback = "Diagnóstico copiado!"
                },
                modifier = Modifier.weight(1f)
            ) {
                Icon(Icons.Rounded.ContentCopy, null, Modifier.size(14.dp))
                Spacer(Modifier.width(4.dp))
                Text("Copiar", fontSize = 11.sp)
            }
            OutlinedButton(
                onClick = {
                    val send = Intent(Intent.ACTION_SEND).apply {
                        type = "text/plain"
                        putExtra(Intent.EXTRA_SUBJECT, "Diagnóstico SeshReel")
                        putExtra(Intent.EXTRA_TEXT, exportDiagnostics())
                    }
                    context.startActivity(Intent.createChooser(send, "Compartilhar diagnóstico"))
                },
                modifier = Modifier.weight(1f)
            ) {
                Icon(Icons.Rounded.Share, null, Modifier.size(14.dp))
                Spacer(Modifier.width(4.dp))
                Text("Enviar", fontSize = 11.sp)
            }
            IconButton(onClick = onClearLogs) {
                Icon(Icons.Rounded.DeleteOutline, contentDescription = "Limpar logs", tint = SrColors.Error)
            }
        }

        if (feedback != null) {
            Text(feedback!!, fontSize = 12.sp, color = SrColors.Success, modifier = Modifier.padding(top = 4.dp))
        }

        Row(
            modifier = Modifier.padding(vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            FilterChip(selected = filter == null, onClick = { filter = null }, label = { Text("Todos", fontSize = 11.sp) })
            LogLevel.entries.forEach { lvl ->
                FilterChip(selected = filter == lvl, onClick = { filter = lvl }, label = { Text(lvl.labelPt, fontSize = 11.sp) })
            }
        }

        LazyColumn(
            modifier = Modifier.weight(1f),
            contentPadding = PaddingValues(vertical = 6.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            items(filtered, key = { it.id }) { ev ->
                val color = when (ev.level) {
                    LogLevel.Error -> SrColors.Error
                    LogLevel.Warn -> SrColors.Warning
                    LogLevel.Info -> SrColors.Indigo
                }
                val bg = when (ev.level) {
                    LogLevel.Error -> SrColors.ErrorSoft
                    LogLevel.Warn -> SrColors.WarningSoft
                    LogLevel.Info -> SrColors.IndigoSoft
                }
                Card(
                    shape = RoundedCornerShape(14.dp),
                    colors = CardDefaults.cardColors(containerColor = scheme.surface),
                    border = BorderStroke(1.dp, if (ev.level == LogLevel.Error) SrColors.Error else scheme.outline),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(timeFmt.format(Date(ev.timestamp)), fontSize = 11.sp, color = scheme.onSurfaceVariant)
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(99.dp))
                                    .background(bg)
                                    .padding(horizontal = 8.dp, vertical = 2.dp)
                            ) {
                                Text(ev.module.uppercase(), fontSize = 10.sp, fontWeight = FontWeight.Bold, color = color)
                            }
                        }
                        Text(ev.message, fontSize = 12.sp)
                        if (!ev.suggestedAction.isNullOrBlank()) {
                            Text("Ação: ${ev.suggestedAction}", fontSize = 11.sp, color = scheme.onSurfaceVariant)
                        }
                    }
                }
            }
            item { Spacer(Modifier.height(12.dp)) }
        }
    }
}
