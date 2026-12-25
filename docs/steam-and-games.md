# Steam e Detecção de Jogos

O SeshReel oferece dois modos de disparo que podem ser usados juntos:

## 1. Detector passivo de processos (`sysinfo`)

- Funciona para Steam, Epic, GOG, jogos fora de loja e aplicativos comuns.
- No Linux, também lê o `cmdline` para reconhecer executáveis Windows rodando via **Proton/Wine**.
- Totalmente passivo: nunca injeta código nem interfere em sistemas anti-cheat.
- Você pode cadastrar jogos manualmente ou abrir a lista colapsada **Detectar aberto** no modal de novo jogo.

## 2. Wrapper CLI (Steam e modo sob demanda)

Em **Propriedades do Jogo > Opções de Inicialização** na Steam, cole o comando exibido na própria tela do jogo dentro do SeshReel:

```bash
# Padrão
seshreel run --game "Nome do Jogo" -- %command%

# Se você já usa GameMode (gamemoderun)
seshreel run --game "Nome do Jogo" -- gamemoderun %command%
```

Comportamento:

- **Nunca bloqueia o jogo:** se o daemon ou o OBS estiverem fora do ar, o jogo abre normalmente.
- **Respeita o botão Ligado/Desligado da Fila:** se a gravação estiver marcada como **Desligado** na aba **Fila**, o `seshreel run` abre o jogo diretamente sem iniciar o SeshReel/OBS, sem `obs-gamecapture` e sem `PULSE_SINK`.
- **Início automático sob demanda:** se o SeshReel estiver fechado, `seshreel run` abre o app minimizado na bandeja automaticamente antes de iniciar o jogo.
- **Fechar automaticamente após o jogo:** em **Ajustes > Geral**, ative **Fechar automaticamente após o jogo** se preferir que o SeshReel encerre sozinho depois que o jogo fechar e a fila de edição/envio terminar.
- **Linux (`obs-vkcapture`):** se `obs-gamecapture` estiver no `PATH`, o wrapper envolve o comando automaticamente (sem duplicar se você já tiver `obs-gamecapture`).
- **Áudio isolado:** quando `seshreel_game_sink` está ativo, exporta `PULSE_SINK=seshreel_game_sink` para que o jogo já nasça isolado do restante do sistema.
