# retroGG — engineering audit, 26 Nov 2026

Scope: the whole app. The backend is the Rust/Tauri 2 core in `src-tauri/`. The frontend is
**not React**: it's TypeScript with plain DOM, in `src/`. The audit also covered the Tauri
config, SQLite, filesystem work, RetroArch, RetroAchievements and packaging.

How it was verified:
- `cargo check`, `cargo clippy`, `cargo fmt --check`, `cargo audit` and `cargo test` (37 tests).
- The 28-screen UI QA with axe accessibility checks, and a 12-round UI soak test with 3,000 games.
- A **real Linux AppImage**, built in Docker (Ubuntu 22.04), and **run on Arch Linux**
  (SteamOS is based on Arch) under a virtual 1280×800 display with up to 2,000 test ROMs.

Results are labelled **verified** (tested here), **verified (unit)** (covered by an automated
test) or **not verified** (needs a Steam Deck).

## A. Issues found and B. fixes

| # | Severity | Component | Issue and root cause | Fix | How it was verified |
|---|---|---|---|---|---|
| 1 | **High** | Rust: import, scan | The UI **froze during imports and scans**. An import held the app's only database mutex for its whole run, and most commands ran on the main (UI) thread waiting on that mutex. | Imports and scans open their own SQLite connection (WAL allows a writer alongside readers). All file and DB commands now run off the UI thread (`spawn_blocking`). Imports and scans are serialized with `try_lock`, so a second one gets a clear message instead of a duplicate insert race. | Code review, clippy, tests. UI soak test: no stalls. |
| 2 | **High** | Rust: network errors | **API key leak.** reqwest errors include the request URL, and RetroAchievements URLs carry the key as `y=…`, so a network error showed the key in an error toast or log. | Every network error drops its URL (`without_url`) and becomes plain language ("Couldn't reach the server…"). | Verified (unit, compile). Code review: no URL reaches `AppError`. |
| 3 | **High** | Launch | **Settings leaked into RetroArch's own config.** RetroArch writes its config back to `retroarch.cfg` on quit, so retroGG's session overrides (save folders, and the RetroAchievements **token** in plain text) would be saved permanently. | The session file sets `config_save_on_exit = "false"`. | Verified (unit): `append_config_sets_dirs_and_cheevos`. |
| 4 | **High** | Performance | **Idle CPU at 103%** on Linux with software rendering. Infinite idle animations (the breathing focus line, which animated `box-shadow`, and the drifting home backdrop) forced continuous repaints. | Idle animations pause after 12 s without input and resume on the next press. The focus pulse now animates opacity only (composited). | **Verified (Linux):** idle CPU went from 102.8% to 4.8%. |
| 5 | Medium | Launch | If retroGG crashed while a game ran, the per-session config file (containing the token) stayed on disk. | Leftover `.session-*.cfg` files are deleted on start. | Code review. |
| 6 | Medium | Launch | Two quick presses on PLAY could start RetroArch twice: the "already running?" check and the spawn weren't atomic. | The running-game lock is held from the check through the spawn. | Code review. |
| 7 | Medium | Launch | RetroArch's error output was read into memory **unbounded** for the whole session. | Only the last 16 KB is kept (`read_tail`). | Code review. |
| 8 | Medium | Metadata | The metadata queue was **unbounded and kept duplicates**: every scan re-queued every cover-less game. | A pending set dedupes the queue. A game is queued at most once. | Code review. |
| 9 | Medium | RetroAchievements | No throttling. Connecting an account with a large library fired hundreds of requests back to back and would hit rate limits (HTTP 429). | At most one request every 400 ms. Syncs are serialized ("A sync is already running"). | Code review. |
| 10 | Medium | Memory | Covers were stored and decoded at full resolution (~1–2 MP PNG, about 6 MB each once decoded). | Covers are decoded, checked and stored as ≤420×560 JPEG (about 0.9 MB decoded, roughly 85% less). Non-images are rejected. | Verified (unit): `covers_are_shrunk_and_junk_rejected`. |
| 11 | Medium | UI | The Library built **every** card at once: 3,000 games meant 3,000 DOM cards. | Paged rendering: 90 cards first, then more just before you reach them. | **Verified (soak):** 90 cards in the DOM with 3,000 games. |
| 12 | Medium | UI | Each background cover update **redrew the whole grid**, losing your scroll position and controller focus. | Updates are batched, and only the changed cards are swapped in place. | Verified (soak, QA). |
| 13 | Medium | Robustness | Release builds used `panic = "abort"`, so a panic in any background thread killed the app. | `panic = "unwind"`. Poisoned locks are recovered instead of unwrapped. A panic hook writes panics to the log. | Code review. |
| 14 | Medium | Linux paths | Without `~/.config/user-dirs.dirs`, the library went to `~/retroGG` instead of `~/Documents/retroGG`, and covers wouldn't display. | Falls back to `~/Documents/retroGG`. The asset scope covers both paths. | **Verified (Linux):** found on a bare Arch install. |
| 15 | Medium | Gaming Mode | The raw Deck controller and Steam's virtual pad could **both** deliver input (double moves). Pad input also drove retroGG while another window had focus. The pad thread woke 60×/s even when idle. | Events from the raw Deck device (28de:1205) are ignored when another pad exists. Input is gated on window focus. The thread sleeps up to 500 ms when nothing is held. | Code review. **Not verified on hardware.** |
| 16 | Medium | Gaming Mode | WebKitGTK's DMA-BUF renderer can show a **blank window under gamescope**. The window wasn't fullscreen when launched from Steam. | Sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` (unless you set it). Goes fullscreen when Steam launched it (`SteamGameId`/`SteamAppId`/gamescope) or with `--fullscreen`. | Code review. **Not verified on hardware.** |
| 17 | Medium | Database | No recovery path for a damaged `library.db`. | Daily `VACUUM INTO` snapshots (newest 5 kept). A damaged file is set aside (never deleted) and the newest healthy snapshot is restored. If there is none, the library is rebuilt by a scan. A start-up notice tells you what happened. | Verified (unit): `damaged_library_is_set_aside_and_restored`. |
| 18 | Medium | Dependencies | `cargo audit`: an SQLite CVE (RUSTSEC-2026-0459) in bundled `libsqlite3-sys` 0.30, and 6 advisories in `zip` 2.6. retroGG never used zip's extract paths, but they were upgraded anyway. `chrono` is unmaintained. | rusqlite 0.32 → 0.43, zip 2 → 9, chrono removed (replaced by 15 lines and a test). | Verified: `cargo audit` reports **0 vulnerabilities**. |
| 19 | Low | Security | The asset protocol could read **any file in `$HOME`**. The UI was granted unused dialog permissions. The CSP had no `object-src`/`base-uri`/`frame-src`. | The scope is limited to `Documents/retroGG/{Covers,States}`. Permissions are `core:default` and `dialog:allow-open` only. The CSP is tightened. The unused `innerHTML` path was removed from the DOM helper. | Verified: QA shows covers still render (demo); app runs on Linux. |
| 20 | Low | Security | "Show in folder" validated paths with `starts_with` on the raw string (`..` could pass). The file-manager process was never reaped. | Paths are canonicalized before the check. The child process is reaped in a thread. | Code review. |
| 21 | Low | Gaming Mode | Steam's **Exit game** kills retroGG together with RetroArch, and there was no guaranteed controller way back. | The session sets RetroArch's menu combo to **L3 + R3**. The guide says to quit from RetroArch's menu. | Verified (unit, config). **Behaviour not verified on hardware.** |
| 22 | Low | Performance | Scans committed one disk sync per game. 2,000 progress events flooded the UI. | Scans commit in batches of 250. Progress is sent at most about 12×/s. | **Verified (Linux):** see section C. |
| 23 | Low | Keyring | Each credential read was a D-Bus call. With no account connected the keyring was still queried at start, which can stall in Gaming Mode. | No account means no keyring access at all. Each secret is read at most once per run (cached). | Code review. |
| 24 | Low | Covers | Cover lookup only worked for exact No-Intro names (found earlier in this session). | Fuzzy match against libretro's real name list. | Verified (live, unit). |
| 25 | Low | Cores | Azahar (the current 3DS core) and bsnes-mercury weren't recognised. | Added. | Verified against this Mac's RetroArch core list. |
| — | Info | Lint | 7 clippy warnings, 168 rustfmt diffs. | Fixed. | `cargo clippy --all-targets`: 0 warnings. `cargo fmt --check`: clean. |

**No issues found:**
- **Command injection:** RetroArch, flatpak and xdg-open all get an argument vector, and no shell is ever used. A test launches a real process with `$(rm -rf ~)`, quotes and Unicode in the path.
- **Path traversal:** backup restore, cover names and save matching.
- **Credentials:** the password is never stored, secrets never go into logs, and the fallback file is `0600`.
- **ROMs and saves:** no code path deletes ROMs or saves. Moves delete the source only after a size-verified copy, and restores back up the current saves first.

## C. Performance results

Measured on Linux (AppImage on Arch Linux in Docker, x86_64, **software rendering** via Xvfb
and Mesa llvmpipe, no GPU). A Steam Deck renders on its GPU, so its CPU numbers should be
lower. RAM is the sum for the whole retroGG process tree: `retrogg`, `WebKitWebProcess` and
`WebKitNetworkProcess`.

| Measure | Result | Notes |
|---|---|---|
| Startup to UI ready | **2.5–4.9 s** (3 runs: 2,476 / 2,536 / 4,921 ms) | includes AppImage self-extraction (`APPIMAGE_EXTRACT_AND_RUN`); FUSE mounting on SteamOS is usually faster |
| RAM right after a 2,000-game scan | **378 MB** | 3 processes; software rendering adds buffers a GPU wouldn't need |
| RAM idle, home screen | **364 MB** with 2,000 games; **236 MB** with 500 games (**175 MB** with reduce motion) | |
| CPU idle (30 s, whole system) | **4.8%** (0.4% with reduce motion) | before the fix: **102.8%** |
| Scan 2,000 new ROMs (Linux) | **1,202 ms** | before batching: **8,257 ms** |
| Scan 3,000 new ROMs (macOS, debug build, test) | 997 ms | rescan of 3,000 known files: 246 ms |
| Query the full library, 3,000 games | 18.7 ms | `large_library_scan_and_query` |
| UI: Library with 3,000 games | 90 cards in the DOM, first page in 11 ms | `scripts/soak.mjs` |
| UI soak: 12 rounds of browsing, filters, search, game pages, every section | DOM nodes 2,358 → 2,358, listeners 208 → 208, JS heap 5.2 → 5.5 MB | flat after warm-up: **no leak**; 0.3 MB is GC noise |
| RAM during a large *copy* import | not measured | the importer works one file at a time, and memory doesn't depend on library size by design |
| GPU usage | not measured | no GPU in the test environment |

## D. Test results

- **Rust:** 37 passed, 0 failed. 1 network test (`live_covers`) is run on demand; it passed on
  25 Nov with real libretro data. They cover:
  - empty and large libraries (3,000 games), duplicates, unusual and Unicode file names,
    corrupt zips, empty files and macOS `._` files;
  - interrupted copies (`.part` cleanup and journal), failed copies, refusing to overwrite,
    moves that keep the source when refused;
  - cue and track sets, organize, save backup, restore and the safety backup, adopting old saves;
  - core selection, missing cores and missing RetroArch, a real process launch with hostile
    paths, Flatpak permission flags;
  - cover matching and shrinking, title parsing, RetroAchievements hash and title matching,
    database recovery and edit protection.
- **UI QA** (`npm run qa`): 28 screens at 1280×800 driven by keyboard (the controller path),
  **0 console errors, 0 axe violations.**
- **UI soak** (`node scripts/soak.mjs`): see section C.
- **Linux runtime** (`packaging/linux-smoke.sh`): the AppImage starts, finds
  `~/Documents/retroGG`, scans, idles. See section C.
- **Not run here:**
  - RetroAchievements against a real account (invalid key, timeout, 429). The code paths exist
    and errors are mapped to messages, but there's no account to test with.
  - Insufficient disk space. A failed copy is tested (it cleans up), but not a full disk.
  - An actual RetroArch game session from the GUI. The launch command is tested by spawning a
    stand-in RetroArch, but not RetroArch itself.
  - Frontend unit tests. The UI is covered by the end-to-end QA and soak scripts instead.

## E. Steam Deck compatibility

| Area | Status |
|---|---|
| AppImage builds for x86_64 Linux (glibc 2.35 baseline; SteamOS has newer) | **Verified** |
| Runs on an Arch-based userland with a standard desktop library set | **Verified** (it needs host fontconfig, harfbuzz, fribidi, X11/Mesa, which SteamOS's desktop has) |
| `~/Documents/retroGG` created and used, no root, per-user install | **Verified** (Linux) |
| Install, update and uninstall scripts | **Verified (Arch Linux):** installs per-user with a launcher and icon, updates in place, and uninstalls; an existing save in `~/Documents/retroGG` survived. **Not run on SteamOS itself.** |
| `steamos-add-to-steam` shortcut | **Not verified.** It's only used when present, and manual steps are documented. |
| Desktop Mode (KDE, Wayland or X11) | **Not verified on hardware** |
| Gaming Mode: fullscreen, focus, gamescope rendering, return after RetroArch | **Not verified on hardware**. Mitigations are in place (issues 15, 16 and 21). |
| Steam Input: built-in controls, no double input | **Not verified on hardware** |
| Touchscreen | Pointer and touch paths exist. **Not verified on hardware.** |
| Flatpak RetroArch launch with `--filesystem` grants | Verified (unit, command line). **Not run.** |
| KWallet or fallback credential storage in Gaming Mode | **Not verified on hardware** |

**Hardware tests still needed** (about 15 minutes on a Deck):
1. Install with `install.sh` and accept "Add to Steam".
2. Launch from Gaming Mode: fullscreen, no blank window, the D-pad moves once per press.
3. Play a game, press L3 + R3, quit, and check you're back in retroGG on the same screen.
4. Connect RetroAchievements in Gaming Mode and check where the key is stored (Settings says which).
5. Touch a card.

## Remaining known limitations

- Stopping a game with Steam's **Exit game** closes retroGG too. Quit from RetroArch's menu instead.
- RetroAchievements matches disc-based systems (PS1, PS2, Saturn, Dreamcast, PSP), DS and 3DS
  **by title**, not by file hash, so a renamed or unusual dump may not match.
- `.7z` archives can't be looked inside: the console comes from the folder name or your choice.
- There's no automatic source for game descriptions.
- The STEAM + X keyboard can't be opened by retroGG.
- If retroGG is restarted while RetroArch is still running, it doesn't know a game is running.
- Updates are manual: run `install.sh` with the new AppImage. There's no auto-updater (it would
  need signing infrastructure).
- The AppImage is 79 MB because it bundles WebKitGTK.
