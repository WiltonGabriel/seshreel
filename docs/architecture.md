# Arquitetura

O **SeshReel** segue um Cargo workspace organizado pelo princípio de responsabilidade única (SRP): cada crate isola uma fronteira do sistema para facilitar testes unitários, manutenção e portabilidade entre Linux e Windows.

## Fluxo de uma sessão

```mermaid
flowchart LR
    A["Watcher (sysinfo) / CLI Wrapper"] --> B["SessionCoordinator"]
    B --> C["OBS WebSocket v5"]
    C --> D["Gravação (SeshReel Game + Audio)"]
    D --> E["FFmpeg (probe + frames .webp)"]
    E --> F["AiProvider (CLI / API) + Memória SQLite"]
    F --> G["Thumbnail local (#NN)"]
    G --> H["Modo Local (.mp4 / .png / .txt / .json)"]
```

## Máquina de estados (recuperação de crash)

Persistida no SQLite em modo **WAL**:

- `recording` — sessão aberta enquanto o jogo/app está ativo. Se o sistema reiniciar abruptamente, o `recover_stale_sessions()` marca a sessão pendente como `failed` no boot com ação sugerida.
- `processing` — `ffprobe`, extração de frames `.webp`, geração de metadados via IA e renderização da thumbnail `#NN`.
- `uploading` — reservado para o upload resumível no YouTube (Fase 4).
- `done` — episódio concluído e salvo no destino.
- `failed` — erro tipado por módulo (`obs`, `ffmpeg`, `ai`, `youtube`, `storage`, `watcher`, `system`) com `root_cause` e `suggested_action`.

## Tabelas principais do SQLite (`migrations/`)

- `settings` — configuração JSON sanitizada (`AppConfig`). Segredos nunca entram no banco.
- `games` — executáveis monitorados, modo de destino, `auto_playlist`, `next_episode_number` e `custom_ai_prompt`.
- `sessions` & `segments` — sessões de gravação e segmentos gerados.
- `episodes` — estado do pipeline, título, descrição, `memory_summary`, caminho de vídeo e thumbnail.
- `logs` — eventos estruturados emitidos via `tracing`.
- `quota_ledger` — contabilização diária de unidades da API do YouTube.

## Segurança e privacidade

- Segredos (`obs_password`, `ai_api_key`, `webhook_url`) ficam no cofre nativo do sistema (`keyring`), com fallback local restrito (`0600` no Unix).
- A exportação de diagnóstico (`.zip`) inclui apenas configuração sanitizada e logs recentes — nunca tokens ou senhas.
- O servidor local escuta estritamente em `127.0.0.1`.
- O watcher é 100% passivo (sem injeção em processos ou anti-cheat).
