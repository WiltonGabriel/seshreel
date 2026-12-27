# Changelog

Todas as mudanças relevantes do **SeshReel** são documentadas neste arquivo.

O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o projeto adota [Semantic Versioning](https://semver.org/lang/pt-BR/) (`MAJOR.MINOR.PATCH`, com pré-releases `-alpha.N`, `-beta.N`, `-rc.N`).

## [0.1.0-beta.9] - 2026-12-27

### Desktop (Linux e Windows)
- **Visibilidade de finalização/merge e vídeos no disco:** novo card `FinalizingRecordingCard` mostrando progresso durante o fechamento/junção de partes, além da seção dedicada `UnuploadedDiskVideosSection` na Fila com sugestões de merge e ações em lote (`/api/recovery/merge`, abrir e excluir).
- **Edição básica padrão focada em AFK:** preset básico agora ativa apenas `cut_afk_freeze: true` (`afk_min_secs: 60`), mantendo `trim_silence_edges: false` e `normalize_audio: false` por padrão. Novo resumo de cortes AFK (`afk_cuts_count` e `afk_removed_secs`) exibido nos cards da Fila e de Concluídos hoje (`show_afk_trim_summary`).
- **Detecção de AFK ultrarrápida e corte lossless sem re-encode:** `detect_afk_freezes` agora usa `-discard nokey` antes de `-i` (~124x em tempo real, quase zero CPU), `render.rs` usa corte lossless (`-c copy` via `lossless_cut.rs`) quando há apenas cortes de AFK sem filtros/overlays, `concat.rs` normaliza `video_track_timescale` e valida duração pós-junção (eliminando o bug de duração inflada para 288h), e arquivos `*_merged*.mp4` são excluídos das sugestões automáticas de merge.
- **Indicador global de gravação, guarda de inatividade e lembrete de sessão longa:** novo `GlobalRecordingBanner`, pontos de status no dock e título dinâmico da janela enquanto grava. Adicionados guarda de inatividade do sistema (`afk_guard_enabled`, `afk_guard_mins`, `afk_guard_action: notify | stop` via Mutter/FreeDesktop D-Bus, `xprintidle` ou Win32 `GetLastInputInfo`) e lembrete de gravação longa (`long_recording_reminder_enabled`, `long_recording_reminder_mins`), todos configuráveis em Ajustes.
- **Nova UI/UX de Ajustes:** menu lateral agrupado em **Captura e Fluxo**, **Edição e Publicação** e **Sistema** (`SettingsSidebar.svelte`), busca instantânea com salto direto para a seção (`settingsIndex.ts`), cards padronizados (`SettingsCard.svelte`), opções avançadas recolhíveis e barra fixa de salvar/descartar (`SettingsSaveBar.svelte`).
- **Organização SRP e documentação:** refatoração ampla de módulos Rust e componentes Svelte seguindo responsabilidade única e adição do `AGENTS.md` com os princípios de engenharia do projeto.

### Android (`io.seshreel.mobile`)
- **Qualidade estática:** correção do alerta CodeQL (`java/constant-comparison`) em `QuotaRepository.kt` retornando valores imutáveis em `loadAiSummaryFromDb()`.

### Segurança, Qualidade e CI/CD
- **GitHub Actions:** adicionado `cargo clippy --workspace --all-targets -- -D warnings` e checagem automática de sincronização de versões (`scripts/check-versions.sh`) no CI, cancelamento de execuções duplicadas (`concurrency`), novo workflow semanal `Security Audit` (`cargo audit` e `npm audit`) e workflow `Dependabot Auto-Merge` para atualizações minor/patch aprovadas pelo CI.
- **Código limpo:** correção de todos os 15 avisos do Clippy no workspace Rust.
- **Repositório GitHub:** habilitação de Private Vulnerability Reporting, auto-merge e exclusão automática de branches após merge.
- **Dependências atualizadas:** mesclados os PRs verdes do Dependabot #29 (`svelte 5.63.0` e `svelte-check`) e #30 (`tokio 1.55.0`, `thiserror`, `uuid`, `zip`).

## [0.1.0-beta.8] - 2026-12-26

### Desktop (Linux e Windows)
- **Resiliência do OBS Studio:** limpeza automática de arquivos `.sentinel/run_*` órfãos antes de abrir o OBS e após encerramento forçado (evitando bloqueio no diálogo de Modo de Segurança do OBS 33+), flag `--disable-missing-files-check`, timeout de conexão WebSocket elevado para **30s** com **1 nova tentativa automática** em gravações e notificação desktop/webhook imediata se a gravação falhar ao iniciar.
- **Limites padrão de armazenamento seguros:** teto padrão do app definido em **100 GB** com ação `cleanup_uploaded` (limpeza automática apenas de vídeos já confirmados no YouTube), retenção padrão de **14 dias** após upload, guarda mínima de disco em **15 GB**, medição automática da pasta padrão `Vídeos/SeshReel`, notificação ao atingir 80%/100% do teto e prioridade imediata para `delete_local_after_upload`.
- **Cota e ledger de uso de IA:** nova migração `0006_ai_usage_ledger.sql` (`ai_usage_ledger`), acompanhamento de tokens e chamadas por provedor e limites diários configuráveis em **Cota** (`QuotaView.svelte`).
- **Controle manual por etapa na Fila e aba Concluídos hoje:** aprovação manual separada antes da edição e antes do envio ao YouTube, botão **Ver vídeo bruto** em todas as etapas, aba de concluídos no dia, pausar/retomar na fila e corte AFK/tela de loading aprimorado no preset básico.

### Android (`io.seshreel.mobile`)
- **Cota de IA e controle por etapa na Fila:** paridade com o ledger de uso de IA em `QuotaScreen.kt` / `QuotaRepository.kt`, controles manuais de aprovação e resumo diário em `QueueScreen.kt`.

## [0.1.0-beta.7] - 2026-12-25

### Desktop (Linux e Windows)
- **Interruptor Ligado/Desligado na Fila (`recording_enabled`):** novo controle persistente no topo da aba **Fila** (`RecordingToggleBar.svelte`). Quando **Desligado**, bloqueia detecção automática de processos, disparo manual e inicialização via **Steam Launch Options** (`seshreel run`), abrindo o jogo normalmente sem iniciar o SeshReel, sem `obs-gamecapture` e sem `PULSE_SINK`.
- **Cancelar + "Excluir arquivo de vídeo também" em todas as etapas:** novo modal unificado (`CancelConfirmModal.svelte`) com confirmação **"Você tem certeza que quer cancelar?"** e checkbox opcional para apagar o arquivo de vídeo em contagem pré-gravação, gravação ativa (`ActiveRecordingCard.svelte`), espera pré-edição, pausa inteligente, edição FFmpeg (`SIGCONT` em processos pausados + cancelamento durante `silencedetect`/`freezedetect`), IA, capa, revisão, upload do YouTube e itens com falha.
- **Corte automático resiliente (`split.rs`):** quando o OBS rejeita `SplitRecordFile` nativo (`RequestProcessingFailed`), faz rotação **Parar + Iniciar** preservando `saved_global_mutes` e `seshreel_game_sink`, com `transition_lock`, guarda no watchdog (`is_splitting`) e `concat` reforçado (`-fflags +genpts`, `-avoid_negative_ts make_zero`, `-movflags +faststart`, verificação de saída não-vazia e limpeza de arquivo parcial em falha).
- **Recuperação no boot e fila pré-edição:** corrigida race condition em `recovery.rs` (limpeza de episódios antigos antes da recuperação de sessões interrompidas + enfileiramento com `progress_registry` via `enqueue_recorded_episodes`). Segmentos extras em `pre_edit.rs` agora ficam com substate `"queued"` (**Na fila**) até o início da sua vez.
- **Organização SRP:** testes do coordinator extraídos para `coordinator/tests.rs` e componentes da Fila divididos em `RecordingToggleBar.svelte`, `ActiveRecordingCard.svelte` e `CancelConfirmModal.svelte`.

### Android (`io.seshreel.mobile`)
- **Cancelar + opção de excluir arquivos em qualquer etapa:** novo diálogo `CancelEpisodeDialog.kt` com título **"Você tem certeza que quer cancelar?"** e checkbox **"Excluir arquivo de vídeo do app também"** em todos os cards da fila, com suporte real a cancelamento cooperativo em `VideoPipeline`, `EpisodeProcessor` e `EpisodePublisher`, além de `EpisodesRepository.deleteEpisode`.

## [0.1.0-beta.6] - 2026-12-22

### Correções e Desempenho
- **`silencedetect` apenas no áudio (`-vn`) + progresso ao vivo:** corrigido bug em que o FFmpeg decodificava todos os frames de vídeo só para detectar silêncios no áudio (levando 13+ min parado em `0%` em gravações longas). Agora usa `-vn` em baixa prioridade (`nice -n 15` / `BELOW_NORMAL`), conclui em segundos e exibe progresso/logs ao vivo no inspetor da Fila com suporte a **Pausar** e **Pular edição**.
- **Descarte limpo durante `paused_smart`:** tarefas de episódios descartados enquanto aguardam pausa inteligente encerram silenciosamente em vez de tentar ler o arquivo apagado e logar `ffprobe_failed`.

## [0.1.0-beta.5] - 2026-12-21

### Desktop (Linux e Windows)
- **Fast-path `-c:v copy` na edição:** quando não há corte de vídeo, tarja ou marca d'água (apenas normalização/redução de ruído de áudio), o SeshReel copia a trilha de vídeo intacta sem re-encodar — reduzindo o tempo de ~10 min a 1100% CPU para segundos e preservando a qualidade original.
- **Preservação de cores BT.709 no re-encode:** FFmpeg agora grava explicitamente `-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv`, evitando leve alteração de cor/contraste no YouTube e navegadores.
- **Aceleração por GPU + baixa prioridade + limite de CPU:** detecção automática de `h264_vaapi` (Linux) e `h264_nvenc`/`h264_amf`/`h264_qsv` (Windows) com fallback transparente para `libx264`, execução via `nice -n 15` / `BELOW_NORMAL_PRIORITY_CLASS` e cap configurável de threads (padrão suave = metade dos núcleos).
- **Corte automático de tela parada / AFK (`freezedetect`):** nova opção configurável dentro da edição (padrão `120s`, com atalhos `60s`, `120s`, `300s`) que não corta gameplay normal, apenas trechos longos parado no menu ou pausa.
- **Preset separado para Jogos (OBS) e perfis em 1 clique:** `game_editing_preset` independente do modo Criador + botões rápidos **Perfil Gamer (leve)** e **Perfil Criador / Político**.
- **Modo de espera pré-edição configurável (`auto_delay` padrão `15s` ou `wait_confirmation`):** ao encerrar a gravação, envia notificação desktop (e opcionalmente foca a janela) antes de iniciar CPU pesada. Na Fila, permite **Ver vídeo bruto**, trocar preset só daquele vídeo, adicionar contexto de 1 linha, **Iniciar agora**, **Adiar +1 min** ou **Descartar**.
- **Inspetor de progresso ao vivo e controle na Fila (`EpisodeProgressInspector`):** barra de progresso em tempo real (`%`, encoder, velocidade, FPS, ETA e tamanho) para edição **e upload do YouTube**, console expansível com logs do FFmpeg, **Pausar / Retomar** (`SIGSTOP`/`SIGCONT` no Linux/macOS + pausa automática quando outro jogo abre no meio da edição) e **Pular edição (usar original)**.
- **Checagem rápida pré-upload:** antes de subir para o YouTube, verifica em segundos se há tela preta ou áudio mudo/ausente e segura o vídeo em revisão com alerta caso detecte problema.
- **Coleção exclusiva `SeshReel` no OBS e aviso PipeWire:** cria/ativa uma coleção dedicada no OBS (`--collection SeshReel`) para isolar cenas pessoais e evitar o popup de compartilhamento de tela do Wayland, além de exibir aviso em **Ajustes > OBS** caso detecte fontes PipeWire remanescentes.
- **Histórico aprimorado e ícone da bandeja dinâmico:** botões **Vídeo** e **Abrir pasta** nos cards do Histórico e tooltip ao vivo na bandeja do sistema mostrando gravação, contagem de edição, `%` de edição/upload ou pronto.

## [0.1.0-beta.4] - 2026-12-20

### Desktop (Linux e Windows)
- **Correção definitiva do áudio isolado (`Só o jogo`) com privacidade garantida:** o sink isolado (`seshreel_game_sink`) agora é criado **antes** de o OBS abrir (com espera de 250 ms para o PipeWire expor o `.monitor`) e a fonte `SeshReel Audio` é recriada limpa ao iniciar a gravação — evitando gravações mudas por `pulse-input` preso a um stream antigo.
- **Fallback para áudio do desktop opt-in (`fallback_to_desktop_audio`, padrão desligado):** o SeshReel nunca vaza o som geral do PC (Discord/navegador) se o isolamento falhar; em vez disso, avisa imediatamente. Quem preferir pode habilitar o fallback opcional em **Ajustes > OBS**.
- **Watchdog de silêncio em tempo real (15s):** verifica no PipeWire se o OBS realmente conectou ao `seshreel_game_sink.monitor` (ignorando `module-loopback`), tenta 1 auto-reparo e notifica caso continue desconectado, além de avisar no log se nenhum stream do jogo for roteado após 25s.
- **Teste rápido de gravação (5s) em Ajustes > OBS:** grava uma amostra de 5s em pasta temporária, valida resolução, tela preta (`blackdetect`), conexão do áudio isolado e pico de volume em dB (`volumedetect`), remove o arquivo temporário imediatamente e exibe o veredito.
- **Recuperação de vídeos não enviados na Fila:** banner automático e botão **Procurar vídeos não enviados**, com seletor de App/Jogo, **Enviar pra Fila** e **Ignorar** (persistido), ignorando arquivos já rastreados (`source_file_path` e `final_file_path`). Cards da Fila agora exibem também o tamanho do arquivo.
- **Dica de desempenho (`x264`):** leitura somente-leitura do `basic.ini` do OBS com aviso em **Ajustes > OBS** caso a gravação esteja usando CPU (`x264`).
- **Confirmações em 2 cliques (`ConfirmButton`):** proteção contra clique acidental em **Limpar logs**, **Desconectar YouTube**, **Limpar arquivos já enviados**, **Restaurar padrão** dos prompts, **Limpar** marca d'água/logo, **Refazer Setup** e **Parar gravação** (após 1 minuto).
- **Segurança e qualidade de vida:** alerta e guarda contra colisão de `inbox_dir` com a pasta de gravação, autonomia estimada de horas livres para gravar em **Cota**, filtro por App/Jogo + busca + botão **Copiar link** no **Histórico**, cabeçalho de diagnóstico enriquecido e logs explícitos de encerramento (bandeja, janela, `SIGINT`/`SIGTERM`, auto-exit).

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
