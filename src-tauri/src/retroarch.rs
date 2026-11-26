//! RetroArch integration: find the install, list its cores, pick the right core for a game,
//! and build the launch command. retroGG never emulates anything itself.

use crate::consoles::ConsoleDef;
use crate::error::{AppError, Result};
use crate::settings::RetroArchSettings;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const FLATPAK_ID: &str = "org.libretro.RetroArch";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Flatpak,
    Steam,
    AppImage,
    Native,
    MacApp,
    Custom,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Install {
    pub kind: Kind,
    /// Executable path, or the flatpak app id.
    pub executable: String,
    pub cores_dir: Option<String>,
    /// RetroArch's own config folder (used to find saves made before retroGG).
    pub config_dir: Option<String>,
    pub cores: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub found: bool,
    pub install: Option<Install>,
    /// Every location checked, for the "how to install" help.
    pub checked: Vec<String>,
}

pub fn core_suffix() -> &'static str {
    if cfg!(target_os = "macos") {
        "_libretro.dylib"
    } else if cfg!(windows) {
        "_libretro.dll"
    } else {
        "_libretro.so"
    }
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

/// Candidate installs in order of preference on SteamOS.
fn candidates() -> Vec<(Kind, PathBuf, Vec<PathBuf>, Option<PathBuf>)> {
    let h = home();
    let xdg_cfg = dirs::config_dir().unwrap_or_else(|| h.join(".config"));
    let mut v = Vec::new();
    if cfg!(target_os = "linux") {
        let fp_cfg = h.join(".var/app").join(FLATPAK_ID).join("config/retroarch");
        for root in [
            h.join(".local/share/flatpak/app").join(FLATPAK_ID),
            PathBuf::from("/var/lib/flatpak/app").join(FLATPAK_ID),
        ] {
            v.push((
                Kind::Flatpak,
                root,
                vec![fp_cfg.join("cores")],
                Some(fp_cfg.clone()),
            ));
        }
        let steam_roots = [
            h.join(".local/share/Steam"),
            h.join(".steam/steam"),
            h.join(".steam/root"),
        ];
        for s in steam_roots {
            let ra = s.join("steamapps/common/RetroArch");
            v.push((
                Kind::Steam,
                ra.join("retroarch"),
                vec![ra.join("cores")],
                Some(ra.clone()),
            ));
        }
        // Games installed on the SD card.
        if let Ok(rd) = std::fs::read_dir("/run/media") {
            for e in rd.flatten() {
                let mut roots = vec![e.path()];
                if let Ok(inner) = std::fs::read_dir(e.path()) {
                    roots.extend(inner.flatten().map(|x| x.path()));
                }
                for r in roots {
                    let ra = r.join("steamapps/common/RetroArch");
                    v.push((
                        Kind::Steam,
                        ra.join("retroarch"),
                        vec![ra.join("cores")],
                        Some(ra.clone()),
                    ));
                }
            }
        }
        for name in ["RetroArch.AppImage", "RetroArch-Linux-x86_64.AppImage"] {
            v.push((
                Kind::AppImage,
                h.join("Applications").join(name),
                vec![xdg_cfg.join("retroarch/cores")],
                Some(xdg_cfg.join("retroarch")),
            ));
        }
        for bin in ["/usr/bin/retroarch", "/usr/local/bin/retroarch"] {
            v.push((
                Kind::Native,
                PathBuf::from(bin),
                vec![
                    xdg_cfg.join("retroarch/cores"),
                    PathBuf::from("/usr/lib/libretro"),
                    PathBuf::from("/usr/lib/x86_64-linux-gnu/libretro"),
                    PathBuf::from("/usr/local/lib/libretro"),
                ],
                Some(xdg_cfg.join("retroarch")),
            ));
        }
    }
    if cfg!(target_os = "macos") {
        let support = h.join("Library/Application Support/RetroArch");
        for app in [
            PathBuf::from("/Applications/RetroArch.app"),
            h.join("Applications/RetroArch.app"),
        ] {
            v.push((
                Kind::MacApp,
                app.join("Contents/MacOS/RetroArch"),
                vec![support.join("cores")],
                Some(support.clone()),
            ));
        }
    }
    if cfg!(windows) {
        for d in [
            "C:\\RetroArch-Win64",
            "C:\\RetroArch",
            "C:\\Program Files\\RetroArch",
        ] {
            let d = PathBuf::from(d);
            v.push((
                Kind::Native,
                d.join("retroarch.exe"),
                vec![d.join("cores")],
                Some(d.clone()),
            ));
        }
    }
    v
}

pub fn list_cores(dirs: &[PathBuf]) -> Vec<String> {
    let suffix = core_suffix();
    let mut out: Vec<String> = dirs
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()
                .and_then(|n| n.strip_suffix(suffix))
                .map(str::to_string)
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

fn first_existing_dir(dirs: &[PathBuf]) -> Option<PathBuf> {
    dirs.iter().find(|d| d.is_dir()).cloned()
}

/// Detects RetroArch. A custom executable in settings wins; then flatpak, Steam, AppImage,
/// and a native package.
pub fn detect(s: &RetroArchSettings) -> Status {
    let mut checked = Vec::new();
    let custom_cores = s.cores_dir.as_ref().map(PathBuf::from);

    if let Some(exe) = s.executable.as_ref().filter(|e| !e.trim().is_empty()) {
        checked.push(exe.clone());
        let p = PathBuf::from(exe);
        if p.exists() {
            let parent = p.parent().map(Path::to_path_buf).unwrap_or_default();
            let mut dirs = vec![];
            if let Some(c) = &custom_cores {
                dirs.push(c.clone());
            }
            dirs.push(parent.join("cores"));
            dirs.push(
                dirs::config_dir()
                    .unwrap_or_default()
                    .join("retroarch/cores"),
            );
            return Status {
                found: true,
                install: Some(Install {
                    kind: Kind::Custom,
                    executable: exe.clone(),
                    cores_dir: first_existing_dir(&dirs).map(|d| d.display().to_string()),
                    config_dir: None,
                    cores: list_cores(&dirs),
                }),
                checked,
            };
        }
    }

    for (kind, exe, mut core_dirs, cfg) in candidates() {
        checked.push(exe.display().to_string());
        if !exe.exists() {
            continue;
        }
        if let Some(c) = &custom_cores {
            core_dirs.insert(0, c.clone());
        }
        let executable = if kind == Kind::Flatpak {
            FLATPAK_ID.to_string()
        } else {
            exe.display().to_string()
        };
        return Status {
            found: true,
            install: Some(Install {
                kind,
                executable,
                cores_dir: first_existing_dir(&core_dirs).map(|d| d.display().to_string()),
                config_dir: cfg.map(|c| c.display().to_string()),
                cores: list_cores(&core_dirs),
            }),
            checked,
        };
    }
    Status {
        found: false,
        install: None,
        checked,
    }
}

/// Which core to use: the game's override, then the console preference, then the first
/// installed default. Errors explain exactly which cores would work.
pub fn resolve_core(
    console: &ConsoleDef,
    install: &Install,
    game_override: Option<&str>,
    s: &RetroArchSettings,
) -> Result<String> {
    let installed = |c: &str| install.cores.iter().any(|x| x == c);
    if let Some(c) = game_override.filter(|c| installed(c)) {
        return Ok(c.to_string());
    }
    if let Some(c) = s.preferred_cores.get(console.id).filter(|c| installed(c)) {
        return Ok(c.clone());
    }
    if let Some(c) = console.cores.iter().find(|c| installed(c)) {
        return Ok(c.to_string());
    }
    Err(AppError::msg(format!(
        "No {} core is installed in RetroArch. Open RetroArch, go to Main Menu › Online Updater › Core Downloader, and install one of: {}.",
        console.name,
        console.cores.join(", ")
    )))
}

pub fn core_path(install: &Install, core: &str) -> Result<PathBuf> {
    let dir = install.cores_dir.as_ref().ok_or_else(|| {
        AppError::msg(
            "RetroArch's cores folder could not be found. Set it in Settings › RetroArch.",
        )
    })?;
    Ok(PathBuf::from(dir).join(format!("{core}{}", core_suffix())))
}

/// Settings retroGG appends for one launch. Only RetroArch reads this file, and it is deleted
/// when the game closes.
pub struct LaunchConfig<'a> {
    pub save_dir: Option<&'a Path>,
    pub state_dir: Option<&'a Path>,
    pub fullscreen: bool,
    pub cheevos: Option<(&'a str, &'a str, bool)>,
}

pub fn render_append_config(c: &LaunchConfig) -> String {
    let mut s = String::from("# Written by retroGG for one session. Safe to delete.\n");
    // RetroArch would otherwise write these session-only overrides (including the
    // RetroAchievements token) into the user's own retroarch.cfg when it quits.
    s += "config_save_on_exit = \"false\"\n";
    // L3 + R3 opens RetroArch's menu, so a controller can always reach "Quit RetroArch".
    s += "input_menu_toggle_gamepad_combo = \"2\"\n";
    let q = |p: &Path| p.display().to_string().replace('"', "");
    if let Some(d) = c.save_dir {
        s += &format!("savefile_directory = \"{}\"\n", q(d));
        s += "sort_savefiles_enable = \"false\"\nsort_savefiles_by_content_enable = \"false\"\n";
    }
    if let Some(d) = c.state_dir {
        s += &format!("savestate_directory = \"{}\"\n", q(d));
        s += "sort_savestates_enable = \"false\"\nsort_savestates_by_content_enable = \"false\"\n";
        s += "savestate_thumbnail_enable = \"true\"\n";
    }
    s += &format!("video_fullscreen = \"{}\"\n", c.fullscreen);
    if let Some((user, token, hardcore)) = c.cheevos {
        s += "cheevos_enable = \"true\"\n";
        s += &format!("cheevos_username = \"{}\"\n", user.replace('"', ""));
        s += &format!("cheevos_token = \"{}\"\n", token.replace('"', ""));
        s += &format!("cheevos_hardcore_mode_enable = \"{hardcore}\"\n");
    }
    s
}

/// Builds the command. Flatpak RetroArch is sandboxed, so retroGG grants it the folders it
/// needs for this run only.
pub fn command(
    install: &Install,
    core: &Path,
    rom: &Path,
    append_cfg: &Path,
    grant: &[&Path],
) -> Command {
    let mut cmd;
    if install.kind == Kind::Flatpak {
        cmd = Command::new("flatpak");
        cmd.arg("run");
        let mut seen = std::collections::HashSet::new();
        for g in grant {
            let s = g.display().to_string();
            if seen.insert(s.clone()) {
                cmd.arg(format!("--filesystem={s}"));
            }
        }
        cmd.arg(FLATPAK_ID);
    } else {
        cmd = Command::new(&install.executable);
    }
    cmd.arg("-L")
        .arg(core)
        .arg(rom)
        .arg("--appendconfig")
        .arg(append_cfg);
    cmd
}

/// Where RetroArch kept saves before retroGG managed them (to copy, never move, old saves).
pub fn legacy_save_dirs(install: &Install) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(c) = &install.config_dir {
        let c = PathBuf::from(c);
        v.push(c.join("saves"));
        v.push(c.join("states"));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consoles;

    fn install(cores: &[&str]) -> Install {
        Install {
            kind: Kind::Native,
            executable: "/usr/bin/retroarch".into(),
            cores_dir: Some("/cores".into()),
            config_dir: None,
            cores: cores.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn picks_override_then_preference_then_default() {
        let snes = consoles::by_id("snes").unwrap();
        let mut s = RetroArchSettings::default();
        let i = install(&["bsnes", "snes9x"]);
        assert_eq!(resolve_core(snes, &i, None, &s).unwrap(), "snes9x");
        s.preferred_cores.insert("snes".into(), "bsnes".into());
        assert_eq!(resolve_core(snes, &i, None, &s).unwrap(), "bsnes");
        assert_eq!(
            resolve_core(snes, &i, Some("snes9x"), &s).unwrap(),
            "snes9x"
        );
        // A preference for a core that isn't installed falls through.
        s.preferred_cores.insert("snes".into(), "missing".into());
        assert_eq!(resolve_core(snes, &i, None, &s).unwrap(), "snes9x");
    }

    #[test]
    fn missing_core_error_is_actionable() {
        let psx = consoles::by_id("psx").unwrap();
        let err = resolve_core(
            psx,
            &install(&["snes9x"]),
            None,
            &RetroArchSettings::default(),
        )
        .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("Core Downloader"));
        assert!(msg.contains("swanstation"));
    }

    #[test]
    fn append_config_sets_dirs_and_cheevos() {
        let cfg = render_append_config(&LaunchConfig {
            save_dir: Some(Path::new("/r/Saves/SNES")),
            state_dir: Some(Path::new("/r/States/SNES")),
            fullscreen: true,
            cheevos: Some(("player", "tok", false)),
        });
        assert!(cfg.contains("savefile_directory = \"/r/Saves/SNES\""));
        assert!(cfg.contains("cheevos_token = \"tok\""));
        assert!(cfg.contains("sort_savefiles_enable = \"false\""));
        assert!(
            cfg.contains("config_save_on_exit = \"false\""),
            "session settings must not leak into retroarch.cfg"
        );
    }

    #[test]
    fn flatpak_command_grants_folders() {
        let mut i = install(&["snes9x"]);
        i.kind = Kind::Flatpak;
        let cmd = command(
            &i,
            Path::new("/c/snes9x_libretro.so"),
            Path::new("/r/g.sfc"),
            Path::new("/r/a.cfg"),
            &[Path::new("/r"), Path::new("/r")],
        );
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().into()).collect();
        assert_eq!(cmd.get_program(), "flatpak");
        assert_eq!(
            args.iter()
                .filter(|a| a.starts_with("--filesystem"))
                .count(),
            1
        );
        assert!(args.contains(&FLATPAK_ID.to_string()));
        assert!(args.contains(&"--appendconfig".to_string()));
    }

    /// Real process launch through a stand-in RetroArch that records its arguments: paths with
    /// spaces, quotes, apostrophes, brackets and non-ASCII must arrive as single, unmodified
    /// arguments (no shell is involved).
    #[cfg(unix)]
    #[test]
    fn launches_with_unusual_paths_intact() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let log = tmp.path().join("args.txt");
        let exe = tmp.path().join("fake retroarch");
        std::fs::write(
            &exe,
            format!(
                "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\" >> '{}'; done\n",
                log.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let dir = tmp.path().join("ROMs/Pokémon & \"Friends\" [!]");
        std::fs::create_dir_all(&dir).unwrap();
        let rom = dir.join("Legend of Zelda, The - Link's Awakening (USA; Rev 1) $(rm -rf ~).gb");
        std::fs::write(&rom, b"x").unwrap();
        let mut i = install(&["gambatte"]);
        i.kind = Kind::Custom;
        i.executable = exe.display().to_string();
        let core = tmp.path().join("cores/gambatte_libretro.so");
        let cfg = tmp.path().join("Metadata/.session-1.cfg");
        let status = command(&i, &core, &rom, &cfg, &[]).status().unwrap();
        assert!(status.success());
        let args: Vec<String> = std::fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(String::from)
            .collect();
        assert_eq!(
            args,
            vec![
                "-L".to_string(),
                core.display().to_string(),
                rom.display().to_string(),
                "--appendconfig".to_string(),
                cfg.display().to_string(),
            ]
        );
    }

    #[test]
    fn missing_install_is_reported_not_panicking() {
        let s = RetroArchSettings {
            executable: Some("/nonexistent/retroarch".into()),
            ..Default::default()
        };
        let st = detect(&s);
        assert!(st.checked.iter().any(|c| c == "/nonexistent/retroarch"));
    }
}
