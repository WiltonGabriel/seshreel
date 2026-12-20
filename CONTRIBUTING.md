# Como contribuir

Obrigado por contribuir com o **SeshReel**! Todas as contribuições submetidas a este repositório são licenciadas sob **GNU AGPLv3** ([LICENSE](LICENSE)).

## Princípios do projeto

1. **Responsabilidade única (SRP):** cada crate/pacote tem uma responsabilidade clara. Prefira criar um módulo pequeno e coeso a inflar arquivos existentes.
2. **Privacidade em código e testes:** nunca inclua nomes de usuário locais, caminhos pessoais, credenciais ou segredos reais em código, fixtures de teste ou documentação.
3. **Sem interferir no jogo:** o watcher deve permanecer passivo e o wrapper `seshreel run` nunca deve impedir o jogo de iniciar.
4. **Segurança no YouTube:** nunca adicione upload direto como `public` sem revisão explícita — o padrão é estritamente `private` ou `unlisted`.

## Padrão de commits e versionamento

- Use **Conventional Commits** (`feat:`, `fix:`, `docs:`, `refactor:`, `chore:`, `ci:`, `security:`).
- Siga **Semantic Versioning (`MAJOR.MINOR.PATCH`)** — veja [docs/versioning-and-releases.md](docs/versioning-and-releases.md).

## Ambiente de desenvolvimento

- **Desktop:** Rust stable (edition 2024), Node.js 22+ e, no Linux, `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, `libssl-dev`, `pkg-config`.
- **Android:** JDK 21 e Android SDK (API 36).

## Verificações antes de abrir Pull Request

```bash
# Frontend + Desktop
npm --prefix web run check
npm --prefix web run build
cargo test --workspace

# Android
cd android && ./gradlew assembleDebug
```
