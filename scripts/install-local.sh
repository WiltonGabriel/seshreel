#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SKIP_BUILD=0
NO_LAUNCH=0
for arg in "$@"; do
  case "$arg" in
    --skip-build) SKIP_BUILD=1 ;;
    --no-launch) NO_LAUNCH=1 ;;
  esac
done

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
ICON_DIR_128="$HOME/.local/share/icons/hicolor/128x128/apps"
ICON_DIR_256="$HOME/.local/share/icons/hicolor/256x256/apps"
ICON_DIR_SCALABLE="$HOME/.local/share/icons/hicolor/scalable/apps"
AUTOSTART_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/autostart"

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR_128" "$ICON_DIR_256" "$ICON_DIR_SCALABLE" "$AUTOSTART_DIR"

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
  install -m 644 "$ROOT_DIR/crates/seshreel-desktop/icons/128x128.png" "$ICON_DIR_128/seshreel.png"
fi
if [[ -f "$ROOT_DIR/crates/seshreel-desktop/icons/128x128@2x.png" ]]; then
  install -m 644 "$ROOT_DIR/crates/seshreel-desktop/icons/128x128@2x.png" "$ICON_DIR_256/seshreel.png"
fi
if [[ -f "$ROOT_DIR/crates/seshreel-desktop/icons/icon.svg" ]]; then
  install -m 644 "$ROOT_DIR/crates/seshreel-desktop/icons/icon.svg" "$ICON_DIR_SCALABLE/seshreel.svg"
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true
fi

cat > "$APP_DIR/seshreel.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=SeshReel
Comment=Gravação automática via OBS e Central de Upload
Exec=$BIN_DIR/seshreel-desktop
Icon=seshreel
Terminal=false
Categories=AudioVideo;Video;Recorder;
StartupNotify=true
EOF

# Only seed autostart on first install (before a saved DB exists).
# Afterwards, seshreel-desktop keeps it in sync with ui.launch_at_login.
if [[ ! -f "$HOME/.local/share/seshreel/seshreel.db" ]]; then
  cat > "$AUTOSTART_DIR/seshreel.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=SeshReel
Comment=Gravação automática via OBS e Central de Upload
Exec="$BIN_DIR/seshreel-desktop" --minimized
Icon=seshreel
Terminal=false
Categories=AudioVideo;Video;Recorder;
StartupNotify=false
X-GNOME-Autostart-enabled=true
EOF
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" 2>/dev/null || true
fi

if [[ "$NO_LAUNCH" -eq 0 && ( -n "${DISPLAY:-}" || -n "${WAYLAND_DISPLAY:-}" ) ]]; then
  if command -v systemd-run >/dev/null 2>&1 && (systemctl --user is-system-running >/dev/null 2>&1 || systemctl --user status >/dev/null 2>&1); then
    systemctl --user stop seshreel-desktop.service 2>/dev/null || true
    systemctl --user reset-failed seshreel-desktop.service 2>/dev/null || true
    systemd-run --user --unit=seshreel-desktop --collect --description="SeshReel Desktop" "$BIN_DIR/seshreel-desktop" --minimized >/dev/null 2>&1
    echo "[seshreel] Relaunched via systemd-run --user (seshreel-desktop.service)."
  elif command -v setsid >/dev/null 2>&1; then
    setsid -f "$BIN_DIR/seshreel-desktop" --minimized >/dev/null 2>&1
    echo "[seshreel] Relaunched detached via setsid (--minimized)."
  else
    nohup "$BIN_DIR/seshreel-desktop" --minimized >/dev/null 2>&1 &
    disown || true
    echo "[seshreel] Relaunched in background (--minimized)."
  fi
fi

echo "[seshreel] Installed:"
echo "  - $BIN_DIR/seshreel"
echo "  - $BIN_DIR/seshreel-desktop"
echo "  - $APP_DIR/seshreel.desktop"
echo "  - $AUTOSTART_DIR/seshreel.desktop"
