#!/usr/bin/env bash
# retroGG installer for SteamOS (Desktop Mode) and other Linux desktops. No root needed.
#   bash install.sh [path/to/retroGG-x.y.z-x86_64.AppImage]
# Installs to ~/Applications/retroGG, adds a launcher to the app menu, and offers to add
# retroGG to Steam. Running it again with a newer AppImage updates retroGG in place.
# Your library (~/Documents/retroGG: ROMs, saves, states, backups) is never touched.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
src="${1:-}"
if [[ -z "$src" ]]; then
  src="$(ls -t "$here"/retroGG-*-x86_64.AppImage 2>/dev/null | head -1 || true)"
fi
if [[ -z "$src" || ! -f "$src" ]]; then
  echo "Couldn't find the retroGG AppImage. Put install.sh next to it, or run:"
  echo "  bash install.sh /path/to/retroGG-x.y.z-x86_64.AppImage"
  exit 1
fi

app_dir="$HOME/Applications/retroGG"
desktop_dir="$HOME/.local/share/applications"
icon_dir="$HOME/.local/share/icons/hicolor/256x256/apps"
mkdir -p "$app_dir" "$desktop_dir" "$icon_dir"

# Copy through a temp name so an interrupted install never leaves a half-written program.
cp -f "$src" "$app_dir/.retroGG.AppImage.new"
chmod 755 "$app_dir/.retroGG.AppImage.new"
mv -f "$app_dir/.retroGG.AppImage.new" "$app_dir/retroGG.AppImage"

if [[ -f "$here/retrogg.png" ]]; then
  cp -f "$here/retrogg.png" "$icon_dir/retrogg.png"
fi

cat > "$desktop_dir/retrogg.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=retroGG
GenericName=Retro game library
Comment=Browse and play your retro games with RetroArch
Exec="$app_dir/retroGG.AppImage" %U
Path=$app_dir
Icon=retrogg
Terminal=false
Categories=Game;Emulator;
Keywords=retro;emulator;retroarch;roms;steam deck;
StartupWMClass=retrogg
DESKTOP
chmod 644 "$desktop_dir/retrogg.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$desktop_dir" >/dev/null 2>&1 || true

echo "retroGG is installed:"
echo "  program:  $app_dir/retroGG.AppImage"
echo "  launcher: $desktop_dir/retrogg.desktop (Applications menu › Games)"
echo "  library:  $HOME/Documents/retroGG (created on first start, never removed)"

# SteamOS ships steamos-add-to-steam, which asks the running Steam client to add a
# non-Steam shortcut. It's the same thing Desktop Mode's "Add to Steam" menu item does.
if command -v steamos-add-to-steam >/dev/null 2>&1; then
  read -r -p "Add retroGG to your Steam library now? [Y/n] " answer || answer="n"
  if [[ ! "$answer" =~ ^[Nn] ]]; then
    if steamos-add-to-steam "$desktop_dir/retrogg.desktop"; then
      echo "Added. In Gaming Mode it's in Library › Non-Steam."
    else
      echo "Steam didn't accept the shortcut. Add it by hand: Steam › Games › Add a Non-Steam Game › retroGG."
    fi
  fi
else
  echo "To play from Gaming Mode: open Steam › Games › Add a Non-Steam Game to My Library › tick retroGG."
fi
