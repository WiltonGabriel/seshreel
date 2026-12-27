#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

CARGO_VER="$(awk -F'"' '/^\[workspace\.package\]/{in_pkg=1} in_pkg && /^version = /{print $2; exit}' Cargo.toml)"
WEB_VER="$(awk -F'"' '/"version":/{print $4; exit}' web/package.json)"
TAURI_VER="$(awk -F'"' '/"version":/{print $4; exit}' crates/seshreel-desktop/tauri.conf.json)"
ANDROID_VER="$(awk -F'"' '/versionName = /{print $2; exit}' android/app/build.gradle.kts)"

echo "Cargo.toml:                         $CARGO_VER"
echo "web/package.json:                   $WEB_VER"
echo "crates/seshreel-desktop/tauri.conf: $TAURI_VER"
echo "android/app/build.gradle.kts:       $ANDROID_VER"

if [[ -z "$CARGO_VER" || "$CARGO_VER" != "$WEB_VER" || "$CARGO_VER" != "$TAURI_VER" || "$CARGO_VER" != "$ANDROID_VER" ]]; then
  echo "ERROR: Version mismatch detected across manifests!" >&2
  exit 1
fi

echo "OK: All versions match ($CARGO_VER)."
