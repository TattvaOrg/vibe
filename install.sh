#!/usr/bin/env sh
set -eu

REPO="TattvaOrg/vibe"
BIN_DIR="${HOME}/.local/bin"
BIN_PATH="${BIN_DIR}/lumn"
DESKTOP_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICON_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"

ASSET_URL="https://github.com/${REPO}/releases/latest/download/lumn-x86_64-unknown-linux-gnu"
ROLLING_URL="https://github.com/${REPO}/releases/download/rolling-main/lumn-x86_64-unknown-linux-gnu"

mkdir -p "$BIN_DIR" "$DESKTOP_DIR" "$ICON_DIR"

echo "Downloading pre-built Lumn binary..."
if ! curl -fsSL "$ASSET_URL" -o "$BIN_PATH"; then
  curl -fsSL "$ROLLING_URL" -o "$BIN_PATH"
fi

chmod +x "$BIN_PATH"

cat > "${DESKTOP_DIR}/lumn.desktop" <<EOF
[Desktop Entry]
Name=Lumn
Comment=Ambient screen-edge rim lighting synced to music
Exec=${BIN_PATH}
Icon=lumn
Terminal=false
Type=Application
Categories=AudioVideo;Utility;
EOF

echo "Installed Lumn to ${BIN_PATH}"
echo "Run 'lumn' (ensure ${BIN_DIR} is in your PATH)."
