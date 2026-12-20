# Changelog

Todas as mudanças relevantes do **SeshReel** são documentadas neste arquivo.

O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o projeto adota [Semantic Versioning](https://semver.org/lang/pt-BR/) (`MAJOR.MINOR.PATCH`, com pré-releases `-alpha.N`, `-beta.N`, `-rc.N`).

## [0.1.0-beta.1] - 2026-12-20

Primeira versão beta pública para **Linux**, **Windows** e **Android** sob licença **GNU AGPLv3**.

### Desktop (Linux e Windows)
- Aplicativo desktop nativo com **Tauri v2 + Rust + Svelte 5** e trava de instância única.
- Gravação automática via **OBS Studio (WebSocket v5)** com `auto_launch`, fechamento limpo, isolamento de áudio do jogo e cena dedicada (`obs-vkcapture` no Wayland / `Game Capture` no Windows).
- **Central de Upload** na tela **Fila** com modos **Bruto → Editar e publicar**, **Pronto → Direto pro YouTube** e **Só editar → Salvar local**, suporte a Shorts/Longos, capa customizada e revisão antes de publicar.
- Separação entre **Jogo** e **Aplicativo** no cadastro, com aviso direto de `obs-gamecapture %command%` e `seshreel run` apenas para jogos.
- Integração completa com **YouTube Data API v3** (OAuth2 PKCE loopback, upload resumível em chunks, `#Shorts`, thumbnail e playlist automática, restrito a **Privado** ou **Não listado**).
- IA plugável (CLI local `agy -p`, `claude -p`, `codex exec` ou API Gemini/OpenAI/Ollama) com descoberta de modelos, análise de áudio opcional e *system prompts* totalmente editáveis.
- Diagnóstico sanitizado (copiar texto ou salvar `.zip`) e correção de logs silenciosos ao sondar OBS fechado.

### Android (`io.seshreel.mobile`)
- Aplicativo Android nativo independente em **Kotlin + Jetpack Compose (Material 3)**.
- **Central de Upload** simplificada (**Editar + IA**, **Já pronto**, **Só editar**) com seletor nativo SAF e recebimento direto via **Compartilhar → SeshReel** (`ACTION_SEND` / `ACTION_SEND_MULTIPLE`).
- Edição de vídeo acelerada por hardware no aparelho via **AndroidX Media3 Transformer** e salvamento em `Filmes / SeshReel`.
- Renderização nativa de capas **Editorial** (institucional), **Limpa** e **Numerada #NN**.
- Integração com **Gemini API** (título, descrição, capítulos, cortes e descoberta de modelos) e **YouTube Data API v3** (OAuth2 PKCE via Custom Tabs, upload resumível).
- Segredos protegidos com **Android Keystore (AES-256-GCM)**.
- Navegação hierárquica correta no botão Voltar do Android (`BackHandler`) em Logs, Assistente e abas principais.

### Infraestrutura e Governança
- Migração oficial de licença para **GNU AGPLv3** (`AGPL-3.0-only`).
- Workflows no GitHub Actions para **CI** (Frontend, Rust Linux/Windows e Android), **CodeQL Security & Quality**, **Dependabot** semanal e **Release multiplataforma** automática (`linux-x86_64.tar.gz`, `windows-x86_64.zip`, `android.apk` e `SHA256SUMS.txt`).
