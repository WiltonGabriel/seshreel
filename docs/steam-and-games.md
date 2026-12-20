# Steam e Detecção de Jogos

O SeshReel oferece dois modos de disparo que podem ser usados juntos:

## 1. Detector passivo de processos (`sysinfo`)

- Funciona para Steam, Epic, GOG, jogos fora de loja e aplicativos comuns.
- No Linux, também lê o `cmdline` para reconhecer executáveis Windows rodando via **Proton/Wine**.
- Totalmente passivo: nunca injeta código nem interfere em sistemas anti-cheat.
- Você pode cadastrar jogos manualmente ou abrir a lista colapsada **Detectar aberto** no modal de novo jogo.

## 2. Wrapper CLI (Steam)

Em **Propriedades do Jogo > Opções de Inicialização** na Steam, cole o comando exibido na própria tela do jogo dentro do SeshReel:

```bash
seshreel run --game "Nome do Jogo" -- %command%
```

Comportamento:

- **Nunca bloqueia o jogo:** se o daemon ou o OBS estiverem fora do ar, o jogo abre normalmente.
- **Linux (`obs-vkcapture`):** se `obs-gamecapture` estiver no `PATH`, o wrapper envolve o comando automaticamente.
- **Áudio isolado:** quando `seshreel_game_sink` está ativo, exporta `PULSE_SINK=seshreel_game_sink` para que o jogo já nasça isolado do restante do sistema.
