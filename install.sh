#!/usr/bin/env sh
set -eu

TARGET_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/ags/lumn"
REPO_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"

mkdir -p "$(dirname "$TARGET_DIR")"
rm -rf "$TARGET_DIR"
cp -R "$REPO_DIR" "$TARGET_DIR"

echo "Installed Lumn AGS widget to $TARGET_DIR"
echo "Run with: ags run -d $TARGET_DIR"
echo "Toggle settings: ags request -i lumn toggle-settings"
