package io.seshreel.mobile.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CleaningServices
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.seshreel.mobile.domain.QuotaSummary
import io.seshreel.mobile.ui.theme.SrColors

@Composable
fun QuotaScreen(
    quota: QuotaSummary,
    cacheBytes: Long,
    onCleanupCache: () -> Unit
) {
    val scheme = MaterialTheme.colorScheme
    val pct = (quota.usedUnits.toFloat() / quota.dailyLimit.coerceAtLeast(1).toFloat()).coerceIn(0f, 1f)
    val approxUploadsLeft = ((quota.dailyLimit - quota.usedUnits).coerceAtLeast(0)) / 1700
    val cacheMb = cacheBytes / (1024.0 * 1024.0)

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        item {
            Column {
                Text("Cota e espaço", fontSize = 24.sp, fontWeight = FontWeight.Bold)
                Text(
                    "A cota gratuita do YouTube renova todo dia (~04h–05h BRT).",
                    fontSize = 12.sp,
                    color = scheme.onSurfaceVariant
                )
            }
        }

        item {
            Card(
                shape = RoundedCornerShape(22.dp),
                colors = CardDefaults.cardColors(containerColor = scheme.surface),
                border = BorderStroke(1.dp, scheme.outline),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Text("YouTube hoje (${quota.date})", fontSize = 13.sp, color = scheme.onSurfaceVariant)
                    Text(
                        "${quota.usedUnits} / ${quota.dailyLimit} unidades",
                        fontSize = 26.sp,
                        fontWeight = FontWeight.Bold
                    )
                    LinearProgressIndicator(
                        progress = { pct },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(10.dp)
                            .clip(RoundedCornerShape(99.dp)),
                        color = if (pct > 0.85f) SrColors.Warning else SrColors.Indigo
                    )
                    Text(
                        "Ainda cabem cerca de $approxUploadsLeft vídeo(s) completos hoje.",
                        fontSize = 12.sp,
                        color = scheme.onSurfaceVariant
                    )
                }
            }
        }

        item {
            val ai = quota.ai
            Card(
                shape = RoundedCornerShape(22.dp),
                colors = CardDefaults.cardColors(containerColor = scheme.surface),
                border = BorderStroke(1.dp, scheme.outline),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            "IA & Tokens (Gemini)",
                            fontSize = 14.sp,
                            fontWeight = FontWeight.SemiBold
                        )
                        Text(
                            if (ai?.quotaExhausted == true) "Cota esgotada" else "Disponível",
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            color = if (ai?.quotaExhausted == true) SrColors.Error else SrColors.Success
                        )
                    }
                    Text(
                        "${ai?.totalTokensToday ?: 0L} tokens hoje",
                        fontSize = 24.sp,
                        fontWeight = FontWeight.Bold
                    )
                    Text(
                        "Modelo: ${ai?.activeModel ?: "gemini-2.5-flash"} · Chamadas hoje: ${ai?.requestsToday ?: 0}",
                        fontSize = 12.sp,
                        color = scheme.onSurfaceVariant
                    )
                    Text(
                        "Entrada: ${ai?.inputTokensToday ?: 0L} · Saída: ${ai?.outputTokensToday ?: 0L} · Histórico: ${ai?.totalTokensAllTime ?: 0L}",
                        fontSize = 11.sp,
                        color = scheme.onSurfaceVariant
                    )
                    if (!ai?.lastQuotaError.isNullOrBlank()) {
                        Text(
                            "Limite atingido hoje: ${ai?.lastQuotaError}",
                            fontSize = 11.sp,
                            color = SrColors.Error
                        )
                    }
                }
            }
        }

        item {
            Card(
                shape = RoundedCornerShape(22.dp),
                colors = CardDefaults.cardColors(containerColor = scheme.surface),
                border = BorderStroke(1.dp, scheme.outline),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Text("Espaço temporário no celular", fontSize = 13.sp, color = scheme.onSurfaceVariant)
                    Text(
                        "${String.format("%.1f", cacheMb)} MB",
                        fontSize = 24.sp,
                        fontWeight = FontWeight.Bold
                    )
                    Text(
                        "Cópias temporárias de vídeos já processados podem ser apagadas com segurança (suas fotos e vídeos da galeria nunca são tocados).",
                        fontSize = 12.sp,
                        color = scheme.onSurfaceVariant
                    )
                    OutlinedButton(onClick = onCleanupCache) {
                        Icon(Icons.Rounded.CleaningServices, null)
                        Spacer(Modifier.width(6.dp))
                        Text("Limpar arquivos temporários")
                    }
                }
            }
        }

        if (quota.entries.isNotEmpty()) {
            item {
                Text(
                    "USO DE HOJE",
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    color = scheme.onSurfaceVariant,
                    letterSpacing = 1.sp
                )
            }
            items(quota.entries, key = { it.id }) { entry ->
                Card(
                    shape = RoundedCornerShape(14.dp),
                    colors = CardDefaults.cardColors(containerColor = scheme.surface),
                    border = BorderStroke(1.dp, scheme.outline),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(entry.operation, fontSize = 13.sp)
                        Text("${entry.units} un", fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = SrColors.Indigo)
                    }
                }
            }
        }

        item { Spacer(Modifier.height(12.dp)) }
    }
}
