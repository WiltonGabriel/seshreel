# Provedores de IA e Thumbnails

O SeshReel usa uma trait única (`AiProvider`) com saída JSON estruturada (`title`, `description`, `chapters`, `tags`, `memory_summary`, `thumbnail_frame_index`).

## 1. CLI Local

Executa uma CLI autenticada localmente em subprocesso (sem interpolação de shell e restrita à pasta temporária dos frames `.webp`):

- **`agy -p`** — preset padrão. O prompt é passado como argumento logo após `-p`.
- **`claude -p`** — suporta o mesmo formato de argumento.
- **Customizado** — qualquer comando local compatível.

## 2. API

- **Gemini API** (ex.: `gemini-2.5-flash`)
- **OpenAI-compatible** (ex.: `gpt-4o-mini` ou gateways compatíveis)
- **Ollama local** (ex.: `llama3.2-vision` em `http://127.0.0.1:11434/v1`)

A chave de API é salva exclusivamente no cofre seguro (`keyring` / fallback `0600`). Use o botão **Testar** em **Ajustes > IA** para validar latência e autenticação.

## 3. Memória entre episódios

Antes de chamar a IA, o pipeline busca no SQLite os últimos episódios concluídos do mesmo jogo (`title` + `memory_summary` de 1 linha) e envia junto com os frames extraídos. Isso garante continuidade factual do ponto em que a sessão parou.

## 4. Prompt do sistema editável

Por padrão, o prompt pede tom **direto, descritivo e neutro** (sem clickbait, exclamações ou marketing) e alterna automaticamente entre **pt-BR** e **en** conforme o idioma escolhido em **Ajustes > Geral**. Você também pode definir um prompt específico por jogo em **Jogos**.

## 5. Thumbnail local (0 tokens extras)

O SeshReel não gasta tokens de geração de imagem: usa o frame escolhido por `thumbnail_frame_index`, aplica opcionalmente um leve ajuste de contraste/nitidez e desenha localmente o selo `#NN` no canto inferior direito.
