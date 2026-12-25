# SeshReel

[![Licença: AGPLv3](https://img.shields.io/badge/Licen%C3%A7a-AGPLv3-blue.svg)](LICENSE)
[![CI](https://github.com/WiltonGabriel/seshreel/actions/workflows/ci.yml/badge.svg)](https://github.com/WiltonGabriel/seshreel/actions/workflows/ci.yml)
[![CodeQL Security & Quality](https://github.com/WiltonGabriel/seshreel/actions/workflows/codeql.yml/badge.svg)](https://github.com/WiltonGabriel/seshreel/actions/workflows/codeql.yml)
[![Último Beta](https://img.shields.io/github/v/release/WiltonGabriel/seshreel?include_prereleases&label=release)](https://github.com/WiltonGabriel/seshreel/releases)

Aplicativo **open source (GNU AGPLv3)** para **Linux, Windows e Android** que grava sessões automaticamente via **OBS Studio**, edita vídeos com FFmpeg (Desktop) ou Media3 Transformer (Android), gera títulos/descrições/capítulos e capas profissionais com IA e publica de forma segura no **YouTube** (sempre **Privado** ou **Não listado**).

> **Versão atual:** **`v0.1.0-beta.7`** (beta pública — Desktop Linux/Windows + Android).

## Plataformas

| Plataforma | Recursos principais |
| --- | --- |
| **Desktop — Linux & Windows** (`Tauri v2 + Rust + Svelte 5`) | Gravação automática via **OBS Studio** (WebSocket v5, `obs-vkcapture` no Wayland, Game Capture no Windows), isolamento de áudio só do jogo, **Central de Upload** (Bruto / Pronto / Só editar local), edição FFmpeg, IA plugável (CLI local `agy -p` / `claude -p` / `codex exec` ou API Gemini/OpenAI/Ollama), capas `#NN` / Editorial / IA, OAuth2 PKCE + upload resumível no YouTube e bandeja do sistema. |
| **Android** (`Kotlin + Jetpack Compose + Media3`) | Focado em criadores sem computador: escolha vídeos da galeria ou envie direto pelo botão **Compartilhar → SeshReel**, edição nativa acelerada por hardware (**AndroidX Media3 Transformer**), capa Editorial institucional, IA via **Gemini API** (prompts editáveis), cofre **Android Keystore (AES-256-GCM)** e upload resumível no YouTube (Privado / Não listado). |

## Downloads (Releases Beta)

Os pacotes prontos para **Linux (`tar.gz`)**, **Windows (`zip`)** e **Android (`apk`)** são compilados automaticamente no GitHub Actions e publicados na aba de Releases:

👉 **[Baixar a última versão em GitHub Releases](https://github.com/WiltonGabriel/seshreel/releases)**

Cada release acompanha o arquivo `SHA256SUMS.txt` para conferência de integridade.

## Principais recursos

- **Central de Upload em todas as plataformas:** escolha entre **Editar + IA** (processamento completo), **Já pronto** (pula a edição e envia direto) ou **Só editar** (salva localmente sem publicar).
- **Controle total na Fila:** interruptor **Ligado/Desligado** no Desktop (respeitado inclusive por `seshreel run` na Steam), **corte automático resiliente** no OBS (nativo ou fallback seguro preservando áudio isolado) e **cancelamento com opção de excluir arquivo** em qualquer etapa no Desktop e no Android.
- **Segurança no YouTube:** upload **sempre** como **Privado** ou **Não listado** (o app nunca publica diretamente como Público).
- **Prompts totalmente editáveis:** customize os *system prompts* de metadados, edição de vídeo e capa direto em **Ajustes**.
- **Suporte a Shorts e vídeos longos:** detecção automática de duração/orientação e aplicação de `#Shorts` com capa personalizada.
- **Privacidade 100% local:** sem servidores centrais, sem telemetria e sem anúncios. Segredos ficam protegidos no cofre nativo do sistema (`keyring` no Desktop / `AndroidKeyStore` no Android).

## Arquitetura do repositório

| Pasta / Crate | Responsabilidade |
| --- | --- |
| `crates/seshreel-core` | Domínio, erros tipados, configuração sanitizável, prompts e traits |
| `crates/seshreel-db` | SQLite embutido (`rusqlite` bundled, WAL), migrações e repositórios |
| `crates/seshreel-secrets` | Cofre nativo do SO (`keyring`) com fallback local restrito (`0600`) |
| `crates/seshreel-logging` | `tracing` estruturado, rotação, SQLite, SSE e exportação de diagnóstico |
| `crates/seshreel-obs` | Cliente OBS WebSocket v5 (`obws`), cena dedicada, áudio isolado e `auto_launch` |
| `crates/seshreel-watcher` | Detector passivo de processos, pasta vigiada e guarda de disco/armazenamento |
| `crates/seshreel-media` | `ffprobe`, concatenação, edição FFmpeg, extração de frames e thumbnails |
| `crates/seshreel-ai` | Drivers CLI e API (Gemini/OpenAI/Ollama), plano de edição e geração de capas |
| `crates/seshreel-destination` | Modo Local e YouTube Data API v3 (OAuth2 PKCE, upload resumível, playlists) |
| `crates/seshreel-pipeline` | Orquestração de sessão, importação direta, revisão e publicação |
| `crates/seshreel-web` | Servidor local `axum` (`127.0.0.1`), API REST, SSE e frontend embutido |
| `crates/seshreel-app` | CLI `seshreel` (`daemon`, `run`, `status`) |
| `crates/seshreel-desktop` | App desktop nativo **Tauri v2** (instância única, bandeja e diálogos nativos) |
| `web/` | Frontend Svelte 5 + Vite + TypeScript + Tailwind CSS v4 |
| `android/` | App Android nativo Kotlin + Jetpack Compose + Material 3 + Media3 |

## Versionamento Semântico

O SeshReel adota **Semantic Versioning (`MAJOR.MINOR.PATCH`)** com pré-releases (`-alpha.N`, `-beta.N`, `-rc.N`), como `v0.1.0-beta.1`. Veja todos os detalhes em [Versionamento e Releases](docs/versioning-and-releases.md) e no [CHANGELOG](CHANGELOG.md).

## Como compilar a partir do código-fonte

### Desktop (Linux e Windows)

Pré-requisitos: **Rust stable (edition 2024)**, **Node.js 20+**, **FFmpeg/ffprobe** e, no Linux, `webkit2gtk-4.1`, `libappindicator3`, `librsvg2`.

```bash
npm --prefix web ci
npm --prefix web run build
cargo test --workspace
cargo build --release --bin seshreel --bin seshreel-desktop
```

### Android

Pré-requisitos: **JDK 21** e **Android SDK (API 36)**.

```bash
cd android
./gradlew assembleRelease
```

## Documentação

- [Arquitetura](docs/architecture.md)
- [Configuração do OBS](docs/obs-setup.md)
- [Provedores de IA e Thumbnails](docs/ai-providers.md)
- [Steam e Jogos](docs/steam-and-games.md)
- [Versionamento e Releases](docs/versioning-and-releases.md)
- [Roadmap](docs/roadmap.md)
- [Política de Privacidade](PRIVACY.md) · [Segurança](SECURITY.md) · [Como contribuir](CONTRIBUTING.md) · [Código de Conduta](CODE_OF_CONDUCT.md)

## Licença

Distribuído sob a licença **[GNU Affero General Public License v3.0 (AGPLv3)](LICENSE)**.
