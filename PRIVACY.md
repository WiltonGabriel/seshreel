# Política de Privacidade — SeshReel

**Última atualização:** 2026-12-20

O **SeshReel** (Desktop Linux/Windows e Android) é um aplicativo **100% local**, de código aberto (**GNU AGPLv3**), executado diretamente no dispositivo do usuário.

## 1. Coleta e compartilhamento de dados
- O SeshReel **não possui servidores centrais**, não exibe anúncios, não usa telemetria e **não coleta, vende ou compartilha** dados pessoais com terceiros.
- Todos os vídeos, metadados, configurações e logs ficam armazenados apenas localmente no dispositivo do usuário.
- No **Android**, o acesso aos vídeos usa apenas o seletor nativo do sistema (SAF / Compartilhar) — o aplicativo **não** solicita acesso amplo à galeria ou aos arquivos pessoais.

## 2. Uso da API do YouTube (Google OAuth)
- Quando o usuário opta por conectar sua própria conta Google via `client_secret.json`, o SeshReel solicita os escopos `youtube` / `youtube.upload` **exclusivamente** para:
  - enviar os vídeos gravados ou selecionados pelo usuário como **Privado** ou **Não listado**;
  - aplicar título, descrição, tags e capa (thumbnail);
  - organizar os vídeos em playlists do próprio canal do usuário.
- As credenciais e tokens OAuth são armazenados **exclusivamente no cofre seguro do dispositivo** (`keyring` no Desktop / `AndroidKeyStore` AES-256-GCM no Android).

## 3. Uso opcional de APIs de IA
- Quando o usuário informa sua própria chave de API (ex.: Gemini ou OpenAI-compatible), apenas os frames e o contexto necessários para gerar título, descrição, capítulos, cortes ou capa são enviados diretamente do dispositivo ao provedor escolhido pelo próprio usuário.

## 4. Revogação de acesso
- O usuário pode desconectar sua conta a qualquer momento dentro do SeshReel (**Ajustes → YouTube → Desconectar**) ou revogar o acesso diretamente em [myaccount.google.com/permissions](https://myaccount.google.com/permissions).

## 5. Contato
- Dúvidas ou solicitações podem ser feitas diretamente ao mantenedor da instância ou repositório onde este aplicativo foi obtido.
