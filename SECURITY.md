# Segurança

## Armazenamento de segredos

- **Desktop (Linux / Windows):** senhas do OBS WebSocket, chaves de API de IA, webhooks e tokens OAuth do YouTube são gravados no cofre nativo do sistema operacional (`keyring`). Quando indisponível, o fallback local usa permissão restrita (`0600` no Unix).
- **Android:** chaves da API Gemini e tokens OAuth do YouTube são criptografados com **Android Keystore (AES-256-GCM)** em armazenamento privado do aplicativo.
- Nunca faça commit de `client_secret*.json`, `secrets.json`, arquivos `.env`, keystores (`*.jks` / `*.keystore`), `local.properties` ou bancos `.db`.

## Diagnóstico sanitizado

Tanto no Desktop quanto no Android, a exportação de diagnóstico inclui apenas logs recentes e nomes das chaves configuradas — **nunca** seus valores secretos.

## Verificação automática

Este repositório utiliza:
- **CodeQL Security & Quality** (varredura estática em Rust, TypeScript/JavaScript, Kotlin e GitHub Actions).
- **Security Audit** semanal (`cargo audit` para Rust e `npm audit` para o frontend).
- **Dependabot** semanal para Cargo, npm, Gradle e GitHub Actions (com auto-merge para atualizações minor/patch que passarem no CI).
- **Secret Scanning & Push Protection** para bloquear envio acidental de credenciais.
- **Private Vulnerability Reporting** para relato confidencial de falhas.

## Como reportar vulnerabilidades

Por favor, **não** abra uma issue pública para falhas de segurança. Use o canal privado de **Security Advisories** do repositório no GitHub descrevendo os passos para reproduzir e o impacto estimado.
