//! The console registry: one table that drives folders, extension matching, cores,
//! RetroAchievements ids, libretro thumbnail names and the UI's media colour.

use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsoleDef {
    /// Stable id stored in the database.
    pub id: &'static str,
    pub name: &'static str,
    /// Short label, also the Saves/States/Covers folder name.
    pub short: &'static str,
    /// Nintendo, Sega, Sony or Other (the UI's console groups).
    pub family: &'static str,
    /// Folder under ROMs/, `/`-separated.
    pub folder: &'static str,
    /// Extensions that only this console uses (lower case, no dot).
    pub extensions: &'static [&'static str],
    /// Extensions this console accepts but shares with others (needs sniffing or a folder hint).
    pub shared_extensions: &'static [&'static str],
    /// libretro core basenames in order of preference (file is `<core>_libretro.<so|dylib|dll>`).
    pub cores: &'static [&'static str],
    /// RetroAchievements console id.
    pub ra_id: Option<u32>,
    /// libretro-thumbnails system name.
    pub thumb_system: &'static str,
    /// Lower-case folder names that hint at this console when sniffing fails.
    pub aliases: &'static [&'static str],
    /// The media colour the UI uses for this console.
    pub color: &'static str,
    /// Release year of the hardware (used to order console lists).
    pub year: u16,
    /// Plain-language BIOS note when the core needs firmware.
    pub bios: Option<&'static str>,
    /// Whether retroGG can compute the RetroAchievements hash itself (cartridge systems).
    pub ra_hashable: bool,
}

const DISC: &[&str] = &["cue", "chd", "iso", "bin", "img", "ccd", "m3u"];

pub static CONSOLES: &[ConsoleDef] = &[
    ConsoleDef {
        id: "nes", name: "Nintendo Entertainment System", short: "NES", family: "Nintendo",
        folder: "Nintendo/NES", extensions: &["nes", "fds", "unf", "unif"], shared_extensions: &[],
        cores: &["mesen", "nestopia", "fceumm"], ra_id: Some(7),
        thumb_system: "Nintendo - Nintendo Entertainment System",
        aliases: &["nes", "famicom", "fc", "nintendo entertainment system"],
        color: "#c8c4bc", year: 1983, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "snes", name: "Super Nintendo", short: "SNES", family: "Nintendo",
        folder: "Nintendo/SNES", extensions: &["sfc", "smc", "swc", "fig", "bs"], shared_extensions: &[],
        cores: &["snes9x", "bsnes", "bsnes_mercury_accuracy", "bsnes_mercury_balanced", "bsnes_hd_beta", "snes9x2010"], ra_id: Some(3),
        thumb_system: "Nintendo - Super Nintendo Entertainment System",
        aliases: &["snes", "sfc", "super nintendo", "super famicom"],
        color: "#8a7fd1", year: 1990, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "gb", name: "Game Boy", short: "Game Boy", family: "Nintendo",
        folder: "Nintendo/Game Boy", extensions: &["gb"], shared_extensions: &[],
        cores: &["gambatte", "sameboy", "mgba"], ra_id: Some(4),
        thumb_system: "Nintendo - Game Boy", aliases: &["gb", "game boy", "gameboy"],
        color: "#a3b86a", year: 1989, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "gbc", name: "Game Boy Color", short: "Game Boy Color", family: "Nintendo",
        folder: "Nintendo/Game Boy Color", extensions: &["gbc"], shared_extensions: &[],
        cores: &["gambatte", "sameboy", "mgba"], ra_id: Some(6),
        thumb_system: "Nintendo - Game Boy Color", aliases: &["gbc", "game boy color", "gameboy color"],
        color: "#d9a43b", year: 1998, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "gba", name: "Game Boy Advance", short: "Game Boy Advance", family: "Nintendo",
        folder: "Nintendo/Game Boy Advance", extensions: &["gba"], shared_extensions: &[],
        cores: &["mgba", "vba_next", "vbam", "gpsp"], ra_id: Some(5),
        thumb_system: "Nintendo - Game Boy Advance", aliases: &["gba", "game boy advance", "gameboy advance"],
        color: "#6c6fe0", year: 2001, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "n64", name: "Nintendo 64", short: "Nintendo 64", family: "Nintendo",
        folder: "Nintendo/Nintendo 64", extensions: &["n64", "z64", "v64"], shared_extensions: &[],
        cores: &["mupen64plus_next", "parallel_n64"], ra_id: Some(2),
        thumb_system: "Nintendo - Nintendo 64", aliases: &["n64", "nintendo 64", "nintendo64"],
        color: "#55a36b", year: 1996, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "nds", name: "Nintendo DS", short: "Nintendo DS", family: "Nintendo",
        folder: "Nintendo/Nintendo DS", extensions: &["nds"], shared_extensions: &[],
        cores: &["melondsds", "melonds", "desmume"], ra_id: Some(18),
        thumb_system: "Nintendo - Nintendo DS", aliases: &["nds", "ds", "nintendo ds"],
        color: "#b9c0cc", year: 2004, bios: None, ra_hashable: false,
    },
    ConsoleDef {
        id: "3ds", name: "Nintendo 3DS", short: "Nintendo 3DS", family: "Nintendo",
        folder: "Nintendo/Nintendo 3DS", extensions: &["3ds", "cci", "cxi", "3dsx"], shared_extensions: &[],
        cores: &["azahar", "citra", "citra_canary"], ra_id: Some(62),
        thumb_system: "Nintendo - Nintendo 3DS", aliases: &["3ds", "n3ds", "nintendo 3ds"],
        color: "#d1495b", year: 2011,
        bios: Some("3DS games must be decrypted dumps (.3ds, .cci, .cxi). Some games also need system files from your own 3DS in RetroArch's system folder."),
        ra_hashable: false,
    },
    ConsoleDef {
        id: "sms", name: "Master System", short: "Master System", family: "Sega",
        folder: "Sega/Master System", extensions: &["sms"], shared_extensions: &[],
        cores: &["genesis_plus_gx", "picodrive", "smsplus"], ra_id: Some(11),
        thumb_system: "Sega - Master System - Mark III", aliases: &["sms", "master system", "mastersystem", "mark iii"],
        color: "#e2533f", year: 1985, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "md", name: "Mega Drive / Genesis", short: "Mega Drive", family: "Sega",
        folder: "Sega/Mega Drive", extensions: &["md", "gen", "smd"], shared_extensions: &["bin"],
        cores: &["genesis_plus_gx", "picodrive", "blastem"], ra_id: Some(1),
        thumb_system: "Sega - Mega Drive - Genesis", aliases: &["md", "megadrive", "mega drive", "genesis", "gen"],
        color: "#4a90e2", year: 1988, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "gg", name: "Game Gear", short: "Game Gear", family: "Sega",
        folder: "Sega/Game Gear", extensions: &["gg"], shared_extensions: &[],
        cores: &["genesis_plus_gx", "picodrive"], ra_id: Some(15),
        thumb_system: "Sega - Game Gear", aliases: &["gg", "game gear", "gamegear"],
        color: "#e8a33d", year: 1990, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "saturn", name: "Sega Saturn", short: "Saturn", family: "Sega",
        folder: "Sega/Saturn", extensions: &[], shared_extensions: DISC,
        cores: &["mednafen_saturn", "yabasanshiro", "kronos"], ra_id: Some(39),
        thumb_system: "Sega - Saturn", aliases: &["saturn", "sega saturn", "ss"],
        color: "#9aa0ad", year: 1994,
        bios: Some("Saturn games need the Saturn BIOS (sega_101.bin or mpr-17933.bin) in RetroArch's system folder."),
        ra_hashable: false,
    },
    ConsoleDef {
        id: "dc", name: "Dreamcast", short: "Dreamcast", family: "Sega",
        folder: "Sega/Dreamcast", extensions: &["gdi", "cdi"], shared_extensions: &["chd", "m3u"],
        cores: &["flycast"], ra_id: Some(40),
        thumb_system: "Sega - Dreamcast", aliases: &["dc", "dreamcast"],
        color: "#f08a3c", year: 1998,
        bios: Some("Dreamcast games run best with dc_boot.bin and dc_flash.bin in RetroArch's system/dc folder."),
        ra_hashable: false,
    },
    ConsoleDef {
        id: "psx", name: "PlayStation", short: "PlayStation", family: "Sony",
        folder: "Sony/PlayStation", extensions: &[], shared_extensions: &["cue", "chd", "pbp", "m3u", "bin", "iso", "img", "ccd"],
        cores: &["swanstation", "mednafen_psx_hw", "mednafen_psx", "pcsx_rearmed"], ra_id: Some(12),
        thumb_system: "Sony - PlayStation", aliases: &["psx", "ps1", "psone", "playstation", "playstation 1"],
        color: "#b0b6c3", year: 1994,
        bios: Some("PlayStation games need a BIOS such as scph5501.bin in RetroArch's system folder."),
        ra_hashable: false,
    },
    ConsoleDef {
        id: "ps2", name: "PlayStation 2", short: "PlayStation 2", family: "Sony",
        folder: "Sony/PlayStation 2", extensions: &[], shared_extensions: &["iso", "chd", "cso", "bin", "cue"],
        cores: &["pcsx2"], ra_id: Some(21),
        thumb_system: "Sony - PlayStation 2", aliases: &["ps2", "playstation 2", "playstation2"],
        color: "#3f6fd8", year: 2000,
        bios: Some("PlayStation 2 games need a PS2 BIOS in RetroArch's system/pcsx2/bios folder."),
        ra_hashable: false,
    },
    ConsoleDef {
        id: "psp", name: "PlayStation Portable", short: "PSP", family: "Sony",
        folder: "Sony/PSP", extensions: &[], shared_extensions: &["iso", "cso", "pbp", "chd"],
        cores: &["ppsspp"], ra_id: Some(41),
        thumb_system: "Sony - PlayStation Portable", aliases: &["psp", "playstation portable"],
        color: "#d6d9e0", year: 2004, bios: None, ra_hashable: false,
    },
    ConsoleDef {
        id: "pce", name: "PC Engine / TurboGrafx-16", short: "PC Engine", family: "Other",
        folder: "Other/PC Engine", extensions: &["pce", "sgx"], shared_extensions: &[],
        cores: &["mednafen_pce_fast", "mednafen_pce"], ra_id: Some(8),
        thumb_system: "NEC - PC Engine - TurboGrafx 16", aliases: &["pce", "pc engine", "pcengine", "turbografx", "tg16"],
        color: "#d0634f", year: 1987, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "a2600", name: "Atari 2600", short: "Atari 2600", family: "Other",
        folder: "Other/Atari 2600", extensions: &["a26"], shared_extensions: &[],
        cores: &["stella", "stella2014"], ra_id: Some(25),
        thumb_system: "Atari - 2600", aliases: &["atari 2600", "2600", "atari2600", "a2600"],
        color: "#c98a4b", year: 1977, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "lynx", name: "Atari Lynx", short: "Lynx", family: "Other",
        folder: "Other/Atari Lynx", extensions: &["lnx"], shared_extensions: &[],
        cores: &["handy", "mednafen_lynx"], ra_id: Some(13),
        thumb_system: "Atari - Lynx", aliases: &["lynx", "atari lynx"],
        color: "#b6a37a", year: 1989, bios: None, ra_hashable: false,
    },
    ConsoleDef {
        id: "ngp", name: "Neo Geo Pocket", short: "Neo Geo Pocket", family: "Other",
        folder: "Other/Neo Geo Pocket", extensions: &["ngp", "ngc"], shared_extensions: &[],
        cores: &["mednafen_ngp", "race"], ra_id: Some(14),
        thumb_system: "SNK - Neo Geo Pocket Color", aliases: &["ngp", "ngpc", "neo geo pocket"],
        color: "#7fb3a8", year: 1998, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "ws", name: "WonderSwan", short: "WonderSwan", family: "Other",
        folder: "Other/WonderSwan", extensions: &["ws", "wsc"], shared_extensions: &[],
        cores: &["mednafen_wswan"], ra_id: Some(53),
        thumb_system: "Bandai - WonderSwan Color", aliases: &["ws", "wsc", "wonderswan"],
        color: "#9c8fc4", year: 1999, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "vb", name: "Virtual Boy", short: "Virtual Boy", family: "Other",
        folder: "Other/Virtual Boy", extensions: &["vb", "vboy"], shared_extensions: &[],
        cores: &["mednafen_vb"], ra_id: Some(28),
        thumb_system: "Nintendo - Virtual Boy", aliases: &["vb", "virtual boy", "virtualboy"],
        color: "#c84a4a", year: 1995, bios: None, ra_hashable: true,
    },
    ConsoleDef {
        id: "32x", name: "Sega 32X", short: "32X", family: "Other",
        folder: "Other/32X", extensions: &["32x"], shared_extensions: &[],
        cores: &["picodrive"], ra_id: Some(10),
        thumb_system: "Sega - 32X", aliases: &["32x", "sega 32x"],
        color: "#c7b26a", year: 1994, bios: None, ra_hashable: true,
    },
];

/// Placeholder console for files we could not identify. Stored as `unknown`.
pub const UNKNOWN: &str = "unknown";

pub fn by_id(id: &str) -> Option<&'static ConsoleDef> {
    CONSOLES.iter().find(|c| c.id == id)
}

/// Every extension retroGG will look at during a scan (plus archives).
pub fn is_candidate_extension(ext: &str) -> bool {
    let ext = ext.to_ascii_lowercase();
    if matches!(ext.as_str(), "zip" | "7z") {
        return true;
    }
    CONSOLES.iter().any(|c| {
        c.extensions.contains(&ext.as_str()) || c.shared_extensions.contains(&ext.as_str())
    })
}

/// Consoles that own this extension outright.
pub fn unique_owner(ext: &str) -> Option<&'static ConsoleDef> {
    let ext = ext.to_ascii_lowercase();
    CONSOLES
        .iter()
        .find(|c| c.extensions.contains(&ext.as_str()))
}

/// Consoles that accept this extension (unique or shared).
pub fn accepting(ext: &str) -> Vec<&'static ConsoleDef> {
    let ext = ext.to_ascii_lowercase();
    CONSOLES
        .iter()
        .filter(|c| {
            c.extensions.contains(&ext.as_str()) || c.shared_extensions.contains(&ext.as_str())
        })
        .collect()
}
