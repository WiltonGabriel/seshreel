# Changelog

Todas as mudanças relevantes do **SeshReel** são documentadas neste arquivo.

O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o projeto adota [Semantic Versioning](https://semver.org/lang/pt-BR/) (`MAJOR.MINOR.PATCH`, com pré-releases `-alpha.N`, `-beta.N`, `-rc.N`).

## [0.1.0-beta.3] - 2026-12-20

### Desktop (Linux e Windows)
- **Pasta padrão `<Vídeos>/SeshReel` e sincronização automática no OBS:** o SeshReel agora define automaticamente a pasta de gravação do OBS via WebSocket v5 (`SetRecordDirectory`) antes de cada gravação.
- **4 modos de organização de pastas (`Ajustes > Destino`):** `app_root` (`Vídeos/SeshReel/`, padrão), `by_game` (`<Jogo>/`), `by_game_date` (`<Jogo>/<AAAA-MM>/`) e `by_date` (`<AAAA-MM>/`), exibindo aviso claro e preview em tempo real.
- **Atraso antes de gravar:** temporizador configurável globalmente (**padrão: `10s`**) e individualmente por jogo/aplicativo (migração SQLite `0005`), com contagem regressiva ao vivo e botão **Cancelar** na Fila.
- **Watchdog do OBS e recuperação automática:** detecta parada manual ou fechamento inesperado do OBS durante a gravação (recuperando o vídeo parcial), testa OBS fechado como aviso calmo (`obs_not_running`) e recupera automaticamente gravações órfãs no boot (`recovery.rs`).
- **Legendas automáticas por IA (opcional):** nova opção em **Ajustes > Estúdio** logo abaixo de **Tarja inferior**, com aviso de consumo maior de API/tempo de renderização, transcrição em JSON/SRT e queima no vídeo via FFmpeg (`libass`) adaptada para 16:9 e Shorts.
- **Execução desacoplada no Linux:** `install-local.sh` agora inicia o app em unidade independente `systemd-run --user` (`seshreel-desktop.service`), evitando encerramento quando o terminal fecha.
- **Estabilidade:** deduplicação de eventos simultâneos (`seshreel run` + `watcher`) para não reiniciar o temporizador de atraso e limpeza de `seshreel_game_sink` órfão no boot.

## [0.1.0-beta.2] - 2026-12-20

### Desktop (Linux e Windows)
- **Inicialização com o sistema (`launch_at_login`):** autostart automático via XDG (Linux) e Registro Run (Windows), com toggle em **Ajustes > Geral**.
- **Modo sob demanda (`auto_exit_after_session`):** nova opção **Fechar automaticamente após o jogo** que aguarda a conclusão da fila de edição/envio (10s de carência) antes de encerrar o app, com aviso sobre o comando de inicialização e atalho para desativar o autostart.
- **Wrapper `seshreel run` aprimorado:** inicia o app desktop minimizado na bandeja quando fechado (fallback headless), ignora wrappers (`reaper`, `gamemoderun`, `obs-gamecapture`) ao extrair o executável e evita duplicar `obs-gamecapture`.
- **Comandos Steam/CLI atualizados:** seletor **Padrão / Com `gamemoderun`** em **Apps** e **Ajustes > Geral**, além de instruções para aplicativos sob demanda.
- **Ícone unificado com o Android:** novo `icon.svg`, PNGs (`32`, `128`, `256`, `512`), `icon.ico` multi-resolução, favicon web e `ReelLogo.svelte` alinhados ao ícone do app mobile.
- **Correções e robustez:** matching de processos Proton/Wine/Windows (truncamento de 15 chars no Linux e caminhos `\`), isolamento de áudio Linux/Windows (`pactl` por índice numérico + restauração de sinks + WASAPI), `kill_on_drop` no provedor CLI, filtro de partes `thought` do Gemini 2.5, upload YouTube em chunks de 256 KiB com privacidade estrita (`private`/`unlisted`), callback OAuth ignorando `/favicon.ico`, renderização de vídeos sem áudio, deduplicação `.mp4`/`.mkv` e recuperação de episódios interrompidos.
- **Organização SRP em submódulos:** `repos/`, `providers/`, `watchers/`, `guards/`, `coordinator/{recording,finalize,lifecycle}`, `components/common/`, `components/games/` e `lib/i18n/`.

### Android (`io.seshreel.mobile`)
- **Singleton `SeshReelApp`** com recuperação automática de episódios interrompidos ao iniciar.
- **`SecretVault` thread-safe** com limpeza e recuperação de chaves corrompidas.
- **`GeminiClient` mais seguro:** chave enviada via header `x-goog-api-key` e filtro de partes `thought`.
- **`YoutubeOAuth`/`YoutubeUploader`:** retries com recuperação `Range: bytes */totalSize` em respostas `308` e loop multi-conexão no callback OAuth ignorando `/favicon.ico`.
- **`VideoEditor` e `VideoPipeline`:** cancelamento seguro, skip de re-encode no-op, tone-mapping HDR→SDR, limpeza de MediaStore, execução serial via `Mutex`, registro de cota de playlist e limpeza segura de temporários.
- **Organização SRP:** repositórios divididos em `data/repo/` e pipeline dividido em `EpisodeProcessor.kt` + `EpisodePublisher.kt`.

### Segurança e Infraestrutura
- Atualização de `zip` para `9.10.0` (0 alertas abertos no Dependabot e CodeQL).
- GitHub Actions pinadas por SHA de commit e proteção da branch `main` ativa.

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
