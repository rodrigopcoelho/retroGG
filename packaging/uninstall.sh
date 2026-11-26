#!/usr/bin/env bash
# Removes the retroGG program and launcher. Your library is kept: ~/Documents/retroGG (ROMs,
# saves, states, covers, backups) is NOT touched. Delete it yourself only if you really want to.
set -euo pipefail
rm -f "$HOME/Applications/retroGG/retroGG.AppImage" "$HOME/Applications/retroGG/.retroGG.AppImage.new"
rmdir "$HOME/Applications/retroGG" 2>/dev/null || true
rm -f "$HOME/.local/share/applications/retrogg.desktop"
rm -f "$HOME/.local/share/icons/hicolor/256x256/apps/retrogg.png"
command -v update-desktop-database >/dev/null && update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
if [[ "${1:-}" == "--logs" ]]; then
  rm -rf "${XDG_STATE_HOME:-$HOME/.local/state}/retroGG"
fi
echo "retroGG was removed. Your games and saves are still in $HOME/Documents/retroGG."
echo "If you added it to Steam, remove the shortcut there: right-click retroGG › Manage › Remove non-Steam game."
echo "Logs: ${XDG_STATE_HOME:-$HOME/.local/state}/retroGG (run with --logs to remove them too)."
