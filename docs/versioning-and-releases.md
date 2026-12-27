# Versionamento e Releases

O **SeshReel** segue rigorosamente o padrão **[Semantic Versioning (SemVer 2.0.0)](https://semver.org/lang/pt-BR/)**:

```text
vMAJOR.MINOR.PATCH[-PRERELEASE.N]
```

## Significado de cada número

| Parte | Quando incrementar | Exemplos |
| --- | --- | --- |
| **MAJOR** | Mudanças incompatíveis de configuração, banco de dados ou API | `1.0.0` → `2.0.0` |
| **MINOR** | Novas funcionalidades compatíveis com versões anteriores | `0.1.0` → `0.2.0` |
| **PATCH** | Correções de bugs, ajustes de segurança ou pequenos polimentos | `0.1.0` → `0.1.1` |
| **PRERELEASE** | Versões de teste antes da versão estável (`-alpha.N`, `-beta.N`, `-rc.N`) | `0.1.0-beta.1` → `0.1.0-beta.2` → `0.1.0` |

## Arquivos sincronizados em cada release

Sempre mantenha a mesma versão em:

1. `Cargo.toml` (`[workspace.package].version`)
2. `web/package.json` (`"version"`)
3. `crates/seshreel-desktop/tauri.conf.json` (`"version"`)
4. `android/app/build.gradle.kts` (`versionName` e incremento de `versionCode`)
5. `CHANGELOG.md`

## Checklist obrigatório antes de cada release

Antes de publicar uma nova tag ou atualizar o aplicativo local:

1. **Pull Requests:** confirme que não há PRs abertos pendentes (`gh pr list --state open`). Mescle os PRs verdes do Dependabot e trate/feche os incompatíveis.
2. **Security & Quality:** confirme **0 alertas abertos** em CodeQL (`code-scanning`), Dependabot alerts e Secret Scanning.
3. **Validação local:** execute `bash scripts/check-versions.sh`, `npm --prefix web run check && npm --prefix web run build`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace`.

## Como publicar uma nova versão

A compilação dos binários de **Linux**, **Windows** e **Android** acontece automaticamente no **GitHub Actions** (sem precisar compilar tudo na máquina local):

```bash
# 1. Atualize as versões acima e o CHANGELOG.md, depois faça commit
git commit -am "chore(release): v0.1.0-beta.2"
git push origin main

# 2. Crie e envie a tag anotada
git tag -a v0.1.0-beta.2 -m "SeshReel v0.1.0-beta.2"
git push origin v0.1.0-beta.2
```

Qualquer tag com `-` (como `-alpha.1`, `-beta.1`, `-rc.1`) é marcada automaticamente como **Pre-release (Beta)** no GitHub Releases.

## Artefatos gerados automaticamente

- `seshreel-<tag>-linux-x86_64.tar.gz` (Desktop + CLI Linux)
- `seshreel-<tag>-windows-x86_64.zip` (Desktop + CLI Windows)
- `SeshReel-<tag>-android.apk` (Aplicativo Android)
- `SHA256SUMS.txt` (hashes de verificação de integridade)

> **Assinatura Android de produção:** para assinar o APK com sua chave definitiva em releases futuras, configure os secrets `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` e `ANDROID_KEY_PASSWORD` no repositório GitHub. Sem eles, os releases beta usam assinatura de debug automaticamente para facilitar a instalação em testes.
