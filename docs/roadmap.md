# Roadmap

## Concluído

- [x] Workspace Rust SRP (13 crates) + app desktop nativo **Tauri v2** + frontend **Svelte 5**
- [x] Bandeja do sistema, temas Claro/Escuro/Sistema, idioma automático (`pt-BR` / `en`) e setup guiado (Wizard)
- [x] Detector passivo de processos (Linux/Windows + Proton/Wine) e wrapper CLI não-bloqueante (`seshreel run`)
- [x] Integração OBS WebSocket v5 com cena dedicada só do jogo (`obs-vkcapture` / `Game Capture`), autoajuste de escala (`OBS_BOUNDS_SCALE_INNER`) e encerramento gracioso (`SIGTERM` / `WM_CLOSE`)
- [x] Isolamento de áudio só do jogo (PipeWire no Linux / WASAPI por processo no Windows) + microfone opcional espelhando `Mic/Aux` do OBS
- [x] Corte automático (`SplitRecordFile` + fallback seguro Parar/Iniciar preservando áudio isolado), junção de final curto (`ffmpeg -f concat -c copy` com `+genpts`/`make_zero`/`+faststart`) e descarte com remoção de arquivo para sessões abaixo do mínimo
- [x] Interruptor mestre **Ligado/Desligado** na Fila (bloqueando watcher, Steam `seshreel run` e gravação manual) e cancelamento unificado com opção de excluir vídeo em qualquer etapa (Desktop e Android)
- [x] Pipeline FFmpeg: `ffprobe`, extração de frames `.webp` e thumbnail `#NN` local (0 tokens extras)
- [x] IA plugável (`agy -p`, `claude -p`, comando customizado, Gemini, OpenAI-compatible, Ollama) com memória entre episódios e prompt editável
- [x] Pausa inteligente (pausa processamento quando há jogo ativo ou CPU elevada)
- [x] Notificações desktop nativas (`notify-send` / Toast Windows) e webhooks (Discord / ntfy) com botão **Testar**
- [x] Setup de mídia portátil no Windows (botão **Baixar FFmpeg portátil** em **Ajustes > Sistema**)
- [x] Revisão rápida na fila (`awaiting_review`) para editar título e descrição antes de publicar
- [x] Modo Local (`.mp4`, `.png`, `.txt`, `.json` organizados por jogo)
- [x] Logs estruturados em tempo real (SSE/Tauri), paginação, busca, filtros e exportação `.zip` sanitizada

## Concluído (Fase 4 + Estúdio Unificado)

- [x] **Modo Unificado** (`Gravar Apps / OBS`, `Criador / Upload direto`, ou `Ambos`) com navegação renomeada para **Apps / Projetos**
- [x] **Setup inicial guiado (6 etapas):** escolha de modo, tutoriais passo a passo (OBS / YouTube / Gemini grátis), Chave API e **Testar** no Wizard, regras claras e **Revisão Final**
- [x] **YouTube Data API v3:** fluxo OAuth2 PKCE com `client_secret.json`, upload resumível em chunks de 8 MiB, privacidade configurável (`Privado`, `Não listado`, `Público`), playlist automática por projeto, `thumbnails.set`, medidor de cota diária com pausa automática
- [x] **Vídeos Curtos (Shorts / TikTok) vs. Longos:** detecção automática configurável (padrão ≤ 180 s / 3 min) + seletor manual no upload direto + `#Shorts` automático + presets diferenciados de edição e capa
- [x] **Edição automática FFmpeg + IA:** presets (`Nenhuma`, `Básica`, `Polida`, `Assistida por IA` via EDL JSON), corte de silêncio, normalização de voz (`loudnorm`), redução de ruído (`afftdn`), tarja inferior (*lower third*), marca d'água PNG e análise de áudio multimodal no Gemini
- [x] **Thumbnails profissionais:** estilos `Limpa`, `Episódio #NN` (cores e posição configuráveis), `Editorial` (gradiente, barra de destaque, sublabel e manchete) e `IA (Gemini)`, com paletas sóbrias e todos os *system prompts* editáveis
- [x] **Limite máximo de armazenamento do app:** medição real de uso, alertas em 80%, ação configurável (`Avisar`, `Pausar gravações`, `Limpar enviados antigos`), retenção em dias e botão de limpeza manual na tela **Cota**
- [x] **Upload direto & pasta vigiada (`inbox_dir`):** arrastar e soltar na tela **Fila** (desktop e web) + importação automática por pasta monitorada
