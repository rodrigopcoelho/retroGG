# retroGG on the Steam Deck

You need: a Steam Deck (or any x86_64 Linux PC), RetroArch, and your own ROM files.
You don't need to compile anything, open a terminal for anything but one install command, or use root.

## 1. Install RetroArch (once)

1. Press **STEAM › Power › Switch to Desktop**.
2. Open **Discover**, search **RetroArch**, install it. (The Steam version of RetroArch also works.)
3. Open RetroArch once, go to **Main Menu › Online Updater › Core Downloader**, and install a core
   for each console you play, for example *Snes9x* (SNES), *Mesen* (NES), *Gambatte* (Game Boy),
   *mGBA* (GBA), *melonDS DS* (DS), *Azahar* (3DS), *SwanStation* (PlayStation), *Genesis Plus GX* (Sega).
4. Consoles that need BIOS files (PlayStation, PS2, Saturn, Dreamcast) need them in RetroArch's
   `system` folder. retroGG tells you which file on the game's page.

## 2. Install retroGG

1. In Desktop Mode, download the release folder (it contains `retroGG-0.1.0-x86_64.AppImage`,
   `install.sh`, `uninstall.sh`, `retrogg.png`) and unzip it, for example into **Downloads**.
2. Open that folder in **Dolphin**, right-click an empty spot › **Open Terminal Here**, and run:

   ```bash
   bash install.sh
   ```

   It copies retroGG to `~/Applications/retroGG/`, adds it to the app menu (Games),
   and asks **"Add retroGG to your Steam library now?"**. Press Enter for yes.

That's it. To **update**, download the new release and run `bash install.sh` again: only the
program file is replaced.

## 3. Add to Steam (if you skipped it, or it didn't work)

1. In Desktop Mode, open **Steam**.
2. **Games › Add a Non-Steam Game to My Library…**
3. Tick **retroGG** in the list (or **Browse…** to `~/Applications/retroGG/retroGG.AppImage`).
4. **Add Selected Programs**.
5. Optional: right-click retroGG › **Properties** to rename it or set artwork
   (the icon is in `~/.local/share/icons/hicolor/256x256/apps/retrogg.png`).
6. **Return to Gaming Mode** (desktop icon).

## 4. Play from Gaming Mode

1. **Library › Non-Steam** › **retroGG** › **Play**. It opens full screen.
2. Put ROMs in `~/Documents/retroGG/ROMs/` (any subfolder) or use **Add games** in retroGG.
   Games on an SD card can be scanned where they are: **Settings › Library › Add a folder to scan**.
3. Pick a game, press **A** on **Play**. RetroArch opens the game.
4. To stop playing, press **L3 + R3** (click both sticks) to open RetroArch's menu ›
   **Quit RetroArch**. You're back in retroGG, where you left off.
   Don't use the STEAM button's **Exit game**: Steam sees retroGG and the game as one, so it
   closes both. (Your saves are still safe; you just land back in the Steam library.)

### Controls

| Button | Action |
|---|---|
| D-pad / left stick | Move |
| A | Select |
| B | Back |
| Y | Favorite |
| X | Search |
| L1 / R1 | Switch section |
| ☰ (Menu) | Manage the game you're on |
| ⧉ (View) | Grid / list in the library |
| STEAM + X | On-screen keyboard (in text fields) |

Steam Input's default **Gamepad** layout is right for retroGG; you don't need to change it.

## 5. RetroAchievements (optional)

**Settings › RetroAchievements › Connect account**: your username, your web API key (from
retroachievements.org › Settings › Keys) and, optionally, your password once so RetroArch can
unlock achievements while you play. The password is never saved. The key and sign-in token are
stored in KWallet when it's running (Desktop Mode); otherwise in a file only your user can read
(`~/Documents/retroGG/Metadata/.credentials`), and Settings tells you which.

## Where things are

| What | Where |
|---|---|
| Program | `~/Applications/retroGG/retroGG.AppImage` |
| Launcher | `~/.local/share/applications/retrogg.desktop` |
| Your library (ROMs, saves, states, covers, backups) | `~/Documents/retroGG/` |
| Settings and library database | `~/Documents/retroGG/Metadata/` |
| Daily library snapshots | `~/Documents/retroGG/Backups/Library/` |
| Logs (for bug reports) | `~/.local/state/retroGG/retrogg.log` |

## Uninstall

```bash
bash ~/Downloads/retroGG/uninstall.sh
```

Removes the program and launcher. **Your games and saves stay** in `~/Documents/retroGG`.
Remove the Steam shortcut in Steam: right-click retroGG › Manage › Remove non-Steam game.

## Troubleshooting

- **Blank window:** retroGG already sets `WEBKIT_DISABLE_DMABUF_RENDERER=1`. If it's still blank,
  set launch options in Steam › Properties to `WEBKIT_DISABLE_COMPOSITING_MODE=1 %command%`.
- **Not full screen in Desktop Mode:** start it with `--fullscreen`. Gaming Mode is always full screen.
- **"No core installed":** install the named core in RetroArch's Core Downloader, then reopen the game.
- **Game closes right away:** usually a missing BIOS; retroGG shows RetroArch's last log lines.
- Anything else: attach `~/.local/state/retroGG/retrogg.log` to your report.
