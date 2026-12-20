#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SKIP_BUILD=0
if [[ "${1:-}" == "--skip-build" ]]; then
  SKIP_BUILD=1
fi

cd "$ROOT_DIR"

if [[ "$SKIP_BUILD" -eq 0 ]]; then
  echo "[seshreel] Checking and building frontend..."
  npm --prefix web run check
  npm --prefix web run build

  echo "[seshreel] Running Rust workspace tests..."
  cargo test --workspace

  echo "[seshreel] Building release binaries..."
  cargo build --release --bin seshreel --bin seshreel-desktop
fi

BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/128x128/apps"

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"

# Gracefully stop any running instances so binary replacement succeeds cleanly.
# Linux truncates /proc/<pid>/comm to 15 chars (`seshreel-deskto`), so match both cmdline and truncated comm.
pkill -TERM -f '/\.local/bin/seshreel-desktop' 2>/dev/null || true
pkill -TERM -x seshreel-deskto 2>/dev/null || true
pkill -TERM -x seshreel 2>/dev/null || true
for _ in 1 2 3 4 5 6; do
  if ! pgrep -f '/\.local/bin/seshreel-desktop' >/dev/null 2>&1 && ! pgrep -x seshreel >/dev/null 2>&1; then
    break
  fi
  sleep 0.5
done
pkill -KILL -f '/\.local/bin/seshreel-desktop' 2>/dev/null || true
pkill -KILL -x seshreel-deskto 2>/dev/null || true
pkill -KILL -x seshreel 2>/dev/null || true

install -m 755 "$ROOT_DIR/target/release/seshreel" "$BIN_DIR/seshreel"
install -m 755 "$ROOT_DIR/target/release/seshreel-desktop" "$BIN_DIR/seshreel-desktop"

if [[ -f "$ROOT_DIR/crates/seshreel-desktop/icons/128x128.png" ]]; then
  install -m 644 "$ROOT_DIR/crates/seshreel-desktop/icons/128x128.png" "$ICON_DIR/seshreel.png"
fi

cat > "$APP_DIR/seshreel.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=SeshReel
Comment=Gravação automática de gameplays via OBS com IA local
Exec=$BIN_DIR/seshreel-desktop
Icon=seshreel
Terminal=false
Categories=AudioVideo;Video;Recorder;
StartupNotify=true
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" 2>/dev/null || true
fi

echo "[seshreel] Installed:"
echo "  - $BIN_DIR/seshreel"
echo "  - $BIN_DIR/seshreel-desktop"
echo "  - $APP_DIR/seshreel.desktop"
