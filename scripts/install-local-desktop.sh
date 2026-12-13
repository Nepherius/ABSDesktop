#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RELEASE_BIN="$ROOT_DIR/src-tauri/target/release/absdesktop"

if [[ ! -x "$RELEASE_BIN" ]]; then
  echo "Release binary not found at $RELEASE_BIN. Run 'npm run tauri:build' first." >&2
  exit 1
fi

BIN_DIR="$HOME/.local/bin"
APPS_DIR="$HOME/.local/share/applications"
ICON_512_DIR="$HOME/.local/share/icons/hicolor/512x512/apps"
ICON_128_DIR="$HOME/.local/share/icons/hicolor/128x128/apps"

mkdir -p "$BIN_DIR" "$APPS_DIR" "$ICON_512_DIR" "$ICON_128_DIR"

install -m755 "$RELEASE_BIN" "$BIN_DIR/absdesktop"
install -m644 "$ROOT_DIR/src-tauri/icons/icon.png" "$ICON_512_DIR/absdesktop.png"
install -m644 "$ROOT_DIR/src-tauri/icons/128x128.png" "$ICON_128_DIR/absdesktop.png"

cat > "$APPS_DIR/absdesktop.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=ABSDesktop
Comment=Native Audiobookshelf Desktop Streaming Client & Overlay HUD
Exec=$BIN_DIR/absdesktop
Icon=$ICON_512_DIR/absdesktop.png
Terminal=false
Categories=AudioVideo;Audio;Player;
StartupWMClass=absdesktop
Keywords=Audiobookshelf;Audiobook;Player;Overlay;
EOF

chmod 644 "$APPS_DIR/absdesktop.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
fi

if command -v kbuildsycoca6 >/dev/null 2>&1; then
  kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
fi

echo "Installed ABSDesktop:"
echo "  Binary:   $BIN_DIR/absdesktop"
echo "  Launcher: $APPS_DIR/absdesktop.desktop"
echo "  Icon:     $ICON_512_DIR/absdesktop.png"
