package io.seshreel.mobile.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun YoutubeTutorialDialog(onDismiss: () -> Unit) {
    val steps = listOf(
        "1. Criar projeto" to "No console.cloud.google.com, crie um projeto novo (ex.: SeshReel).",
        "2. Ativar YouTube Data API v3" to "Vá em APIs e Serviços → Biblioteca, pesquise YouTube Data API v3 e clique em Ativar.",
        "3. Configurar Google Auth Platform" to "Em Começar, informe nome do app, e-mail de suporte e escolha Externo. Em Público-alvo, adicione o Gmail da conta como usuário de teste (ou publique com uma página simples de privacidade para o login não expirar em 7 dias).",
        "4. Criar credencial Desktop" to "Em Clientes → Criar cliente, selecione App para computador (Desktop app), baixe o arquivo client_secret.json e cole ou importe aqui no app.",
        "5. Conectar a conta" to "Toque em Conectar conta Google, escolha o canal e confirme as permissões. Depois disso o uso diário é só escolher o vídeo."
    )

    AlertDialog(
        onDismissRequest = onDismiss,
        title = {
            Text(
                "Como configurar o YouTube",
                fontWeight = FontWeight.Bold,
                fontSize = 18.sp
            )
        },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text(
                    "Esta configuração é feita uma única vez por quem prepara o celular.",
                    fontSize = 12.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                steps.forEach { (title, body) ->
                    Card(
                        shape = RoundedCornerShape(12.dp),
                        colors = CardDefaults.cardColors(
                            containerColor = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.6f)
                        )
                    ) {
                        Column(modifier = Modifier.padding(12.dp)) {
                            Text(title, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                            Text(
                                body,
                                fontSize = 12.sp,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text("Entendi")
            }
        }
    )
}
