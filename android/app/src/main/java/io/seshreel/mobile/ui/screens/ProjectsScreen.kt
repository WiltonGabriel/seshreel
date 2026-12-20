package io.seshreel.mobile.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.PlaylistPlay
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.seshreel.mobile.domain.EditingPreset
import io.seshreel.mobile.domain.Project
import io.seshreel.mobile.domain.ThumbnailStyle
import io.seshreel.mobile.domain.YoutubePrivacy
import io.seshreel.mobile.ui.theme.SrColors

@Composable
fun ProjectsScreen(
    projects: List<Project>,
    onCreateProject: (String, Boolean, String?) -> Unit,
    onUpdateProject: (Project) -> Unit,
    onDeleteProject: (Long) -> Unit
) {
    var editingProject by remember { mutableStateOf<Project?>(null) }
    var showCreateDialog by remember { mutableStateOf(false) }
    val scheme = MaterialTheme.colorScheme

    if (showCreateDialog) {
        ProjectEditorDialog(
            title = "Novo projeto / playlist",
            initial = null,
            onDismiss = { showCreateDialog = false },
            onSave = { name, autoPl, prompt, _, _, _ ->
                onCreateProject(name, autoPl, prompt)
                showCreateDialog = false
            }
        )
    }

    editingProject?.let { proj ->
        ProjectEditorDialog(
            title = "Editar projeto",
            initial = proj,
            onDismiss = { editingProject = null },
            onSave = { name, autoPl, prompt, editOv, thumbOv, privOv ->
                onUpdateProject(
                    proj.copy(
                        name = name,
                        autoPlaylist = autoPl,
                        customAiPrompt = prompt,
                        editingPresetOverride = editOv,
                        thumbnailStyleOverride = thumbOv,
                        privacyOverride = privOv
                    )
                )
                editingProject = null
            }
        )
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column {
                    Text("Projetos", fontSize = 24.sp, fontWeight = FontWeight.Bold)
                    Text(
                        "Cada projeto vira uma playlist organizada no YouTube.",
                        fontSize = 12.sp,
                        color = scheme.onSurfaceVariant
                    )
                }
                Button(
                    onClick = { showCreateDialog = true },
                    colors = ButtonDefaults.buttonColors(containerColor = SrColors.Indigo),
                    shape = RoundedCornerShape(14.dp)
                ) {
                    Icon(Icons.Rounded.Add, null, Modifier.size(18.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Novo")
                }
            }
        }

        items(projects, key = { it.id }) { proj ->
            Card(
                shape = RoundedCornerShape(20.dp),
                colors = CardDefaults.cardColors(containerColor = scheme.surface),
                border = BorderStroke(1.dp, scheme.outline),
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(42.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(SrColors.IndigoSoft),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(Icons.AutoMirrored.Rounded.PlaylistPlay, null, tint = SrColors.Indigo)
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Text(proj.name, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                        Text(
                            "Próximo #${String.format("%02d", proj.nextEpisodeNumber)} · " +
                                if (proj.autoPlaylist) "Playlist automática" else "Sem playlist",
                            fontSize = 12.sp,
                            color = scheme.onSurfaceVariant
                        )
                    }
                    IconButton(onClick = { editingProject = proj }) {
                        Icon(Icons.Rounded.Edit, contentDescription = "Editar", tint = scheme.onSurfaceVariant)
                    }
                    if (projects.size > 1) {
                        IconButton(onClick = { onDeleteProject(proj.id) }) {
                            Icon(Icons.Rounded.DeleteOutline, contentDescription = "Excluir", tint = SrColors.Error)
                        }
                    }
                }
            }
        }

        item { Spacer(Modifier.height(12.dp)) }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ProjectEditorDialog(
    title: String,
    initial: Project?,
    onDismiss: () -> Unit,
    onSave: (String, Boolean, String?, EditingPreset?, ThumbnailStyle?, YoutubePrivacy?) -> Unit
) {
    var name by remember { mutableStateOf(initial?.name.orEmpty()) }
    var autoPlaylist by remember { mutableStateOf(initial?.autoPlaylist ?: true) }
    var prompt by remember { mutableStateOf(initial?.customAiPrompt.orEmpty()) }
    var editOv by remember { mutableStateOf(initial?.editingPresetOverride) }
    var thumbOv by remember { mutableStateOf(initial?.thumbnailStyleOverride) }
    var privOv by remember { mutableStateOf(initial?.privacyOverride) }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title, fontWeight = FontWeight.Bold) },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text("Nome do projeto / playlist") },
                    placeholder = { Text("Ex.: Obras na Cidade") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Playlist automática", fontSize = 13.sp)
                    Switch(checked = autoPlaylist, onCheckedChange = { autoPlaylist = it })
                }
                OutlinedTextField(
                    value = prompt,
                    onValueChange = { prompt = it },
                    label = { Text("Contexto fixo para a IA (opcional)") },
                    minLines = 2,
                    maxLines = 3,
                    modifier = Modifier.fillMaxWidth()
                )
                if (initial != null) {
                    Text("Edição deste projeto", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        FilterChip(selected = editOv == null, onClick = { editOv = null }, label = { Text("Padrão", fontSize = 11.sp) })
                        EditingPreset.entries.forEach { p ->
                            FilterChip(selected = editOv == p, onClick = { editOv = p }, label = { Text(p.labelPt, fontSize = 11.sp) })
                        }
                    }
                    Text("Capa deste projeto", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        FilterChip(selected = thumbOv == null, onClick = { thumbOv = null }, label = { Text("Padrão", fontSize = 11.sp) })
                        ThumbnailStyle.entries.forEach { t ->
                            FilterChip(selected = thumbOv == t, onClick = { thumbOv = t }, label = { Text(t.labelPt, fontSize = 11.sp) })
                        }
                    }
                    Text("Privacidade deste projeto", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        FilterChip(selected = privOv == null, onClick = { privOv = null }, label = { Text("Padrão", fontSize = 11.sp) })
                        YoutubePrivacy.entries.forEach { p ->
                            FilterChip(selected = privOv == p, onClick = { privOv = p }, label = { Text(p.labelPt.substringBefore(" "), fontSize = 11.sp) })
                        }
                    }
                }
            }
        },
        confirmButton = {
            Button(
                onClick = { onSave(name.trim().ifEmpty { "Publicações" }, autoPlaylist, prompt.trim().takeIf { it.isNotEmpty() }, editOv, thumbOv, privOv) },
                enabled = name.isNotBlank()
            ) {
                Text("Salvar")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancelar") }
        }
    )
}
