# Configuração do OBS Studio

O **SeshReel** respeita 100% das configurações de resolução, FPS, encoder, bitrate e formato que você já escolheu no OBS. Ele apenas gerencia a cena dedicada de captura de jogo, o áudio e o ciclo de gravação.

## 1. WebSocket v5

1. No OBS Studio (30.2+ recomendado para `SplitRecordFile`), abra **Ferramentas > Configurações do Servidor WebSocket**.
2. Ative **Habilitar servidor WebSocket**.
3. Anote a porta (padrão `4455`) e a senha, depois informe em **Ajustes > OBS** no SeshReel e clique em **Testar**.

## 2. Cena dedicada (`SeshReel`)

Clique em **Configurar cena** em **Ajustes > OBS**:

- **Linux Wayland:** instala/usa `obs-vkcapture` (`vkcapture-source`), evitando o popup de compartilhamento de tela do portal.
- **Windows:** usa `Game Capture` (`game_capture`).
- **Autoajuste de escala:** aplica `OBS_BOUNDS_SCALE_INNER` centralizado no canvas base do OBS para que qualquer resolução de jogo encaixe sem cortar bordas.

## 3. Áudio (padrão PS5 / Steam)

- **Só o jogo (padrão):**
  - No **Linux (PipeWire)**, cria temporariamente o sink isolado `seshreel_game_sink` com `module-loopback` dinâmico (você continua ouvindo no fone/caixa normalmente). Navegador, Discord e música ficam fora da gravação. Ao terminar, o sink é removido automaticamente.
  - No **Windows**, usa captura de áudio por processo (`wasapi_process_output_capture`).
- **Microfone (desligado por padrão):**
  - Quando ativado em **Ajustes > OBS**, o SeshReel espelha o **`Mic/Aux` nativo do OBS**, preservando filtros (RNNoise, compressor, ganho).
  - Enquanto grava, entradas globais não utilizadas são silenciadas temporariamente e restauradas ao final.

## 4. Encerramento limpo

Quando o SeshReel abre o OBS automaticamente e fecha ao terminar, ele envia encerramento gracioso (`SIGTERM` no Linux/macOS, `taskkill /PID` sem `/F` no Windows) e aguarda até 5s antes de forçar, evitando a tela *"OBS não foi encerrado corretamente"*.

## 5. Perfis recomendados para YouTube

Se você apaga o `.mp4` local após o upload (ou tem espaço sobrando), gravar em **1440p60 (Quad HD)** traz uma vantagem grande no YouTube: força o codec **VP9** (muito mais nitidez e menos blocos em cenas escuras/movimento rápido do que 1080p AVC1).

### Vídeo (`Configurações > Vídeo`)

| Perfil | Resolução base | Resolução de saída | Filtro | FPS |
| --- | --- | --- | --- | --- |
| Equilibrado (1080p60) | `1920x1080` | `1920x1080` | Bicúbico | `60` |
| Quad HD YouTube (1440p60) | `2560x1440` | `2560x1440` | Bicúbico (ou Lanczos se reduzir) | `60` |

### Saída (`Configurações > Saída > Modo Avançado > Gravação`)

- **Formato:** `MP4 Híbrido` (ou `MKV`) — seguro contra crash e compatível com `SplitRecordFile`.
- **Encoder por GPU:**
  - **AMD (Linux):** `FFMPEG VAAPI HEVC` (preferível ao H.264 em placas RX 6000/7000 para maior qualidade por MB).
  - **NVIDIA:** `NVENC HEVC` (ou `NVENC AV1` em RTX 40+).
  - **Intel:** `QuickSync HEVC`.
- **Controle de taxa:** `CQP` entre **`20` e `22`** (`20` mais nítido, `22` arquivos menores).
- **Intervalo de keyframes:** `2 s`.
- **Áudio:** AAC `48 kHz`, estéreo, **`192`–`256 kbps`**.
