# retroGG

A retro game library and RetroArch launcher for the Steam Deck.

## Download

**[⬇ Download retroGG for Steam Deck (v0.1.0)](https://github.com/rodrigopcoelho/retroGG/releases/latest/download/retroGG-0.1.0-steamdeck.zip)**: one zip with the app, the installer and the guide.

Or pick files from the [latest release](https://github.com/rodrigopcoelho/retroGG/releases/latest):
[AppImage](https://github.com/rodrigopcoelho/retroGG/releases/latest/download/retroGG-0.1.0-x86_64.AppImage) ·
[install.sh](https://github.com/rodrigopcoelho/retroGG/releases/latest/download/install.sh) ·
[uninstall.sh](https://github.com/rodrigopcoelho/retroGG/releases/latest/download/uninstall.sh)

Install in Desktop Mode: unzip, open a terminal in that folder, run `bash install.sh`, and say yes
to "Add to Steam". Full steps: [STEAM_DECK.md](STEAM_DECK.md).

> This repository is private: sign in to GitHub in the Deck's browser before downloading.

**Steam Deck users:** see [STEAM_DECK.md](STEAM_DECK.md) for install and Gaming Mode setup. Engineering audit and measurements: [AUDIT_REPORT.md](AUDIT_REPORT.md).

A retro game library and RetroArch launcher for the Steam Deck. The core is written in Rust (Tauri 2), and the UI is a lightweight, controller-first WebView.

## Run

```bash
npm install
npm run tauri dev        # the app
npm run tauri build      # AppImage / .deb (build on Linux for SteamOS)
npm run dev              # UI only in a browser, with a demo library
```

On Linux you need the Tauri prerequisites (`webkit2gtk-4.1`, `libudev`, `libdbus-1`).

## What it does

- Creates `~/Documents/retroGG/{ROMs,Saves,States,Covers,Metadata,Backups}` with a folder for each console (NES through Nintendo 3DS, Sega, PlayStation and more).
- Nintendo 3DS runs on RetroArch's Azahar core (or Citra). Games must be decrypted dumps (`.3ds`, `.cci`, `.cxi`, `.3dsx`); `.cia` installers aren't launchable.
- Identifies ROMs by extension, file header (Mega Drive, PS1/PS2/PSP/Saturn discs, PBP), what's inside zip files, or folder name.
- Finds duplicates by CRC. It never deletes or overwrites ROMs, and copies go through a temp file so an interrupted copy can be recovered.
- Finds RetroArch (Flatpak, Steam, AppImage or system package), picks a core for each console, and launches games. Saves and states go to `retroGG/Saves` and `retroGG/States`.
- Saves: lists each game's saves, backs them up, and restores backups (it backs up the current saves before restoring).
- RetroAchievements: uses the official web API. The API key and RetroArch token go in the system keyring. Your password is never stored.
- Box art comes from libretro-thumbnails, with its GitHub mirror as a fallback.

Tests: `cd src-tauri && cargo test` (26 tests). UI QA: `npm run build && npm run preview`, then `npm run qa`.

## Release build (SteamOS AppImage)

```bash
packaging/build-appimage.sh      # Docker; writes release/ (AppImage, install.sh, uninstall.sh, guide)
packaging/linux-smoke.sh release/retroGG-0.1.0-x86_64.AppImage   # run + measure on Arch Linux
node scripts/soak.mjs            # UI leak test (needs `npm run preview`)
```

Pushing a `v*` tag runs `.github/workflows/release.yml`, which tests and publishes the AppImage.
