//! ROM identification: which console a file belongs to, what the game is called, and the
//! fingerprints used for duplicate detection and RetroAchievements matching.

use crate::consoles::{self, ConsoleDef};
use crate::error::Result;
use md5::{Digest, Md5};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Files above this size get a fast fingerprint (size + first/last 4 MB) instead of a full CRC.
const FULL_HASH_LIMIT: u64 = 256 * 1024 * 1024;
/// RetroAchievements hashing reads the whole ROM; cartridge ROMs are far below this.
const RA_HASH_LIMIT: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedName {
    pub title: String,
    pub region: Option<String>,
    pub year: Option<i64>,
    pub disc: Option<u32>,
}

/// Parses No-Intro / Redump style names: `Legend of Zelda, The - A Link to the Past (USA) [!]`.
pub fn parse_title(stem: &str) -> ParsedName {
    let mut base = stem.replace('_', " ");
    let mut region = None;
    let mut year = None;
    let mut disc = None;

    let mut tags = Vec::new();
    let mut out = String::new();
    let mut depth = 0;
    let mut cur = String::new();
    for ch in base.chars() {
        match ch {
            '(' | '[' => {
                if depth == 0 {
                    cur.clear();
                } else {
                    cur.push(ch);
                }
                depth += 1;
            }
            ')' | ']' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    tags.push(cur.trim().to_string());
                } else {
                    cur.push(ch);
                }
            }
            _ if depth > 0 => cur.push(ch),
            _ => out.push(ch),
        }
    }
    // Drop dump/scene noise that isn't part of the name: a leading release number
    // ("4527 Legend of Zelda…"), "Decrypted", "Multi5", "Trimmed" and the like.
    let mut words: Vec<&str> = out.split_whitespace().collect();
    if words.len() > 1
        && (3..=5).contains(&words[0].len())
        && words[0].chars().all(|c| c.is_ascii_digit())
    {
        words.remove(0);
    }
    words.retain(|w| !is_junk_word(w));
    base = words.join(" ");

    const REGIONS: &[&str] = &[
        "USA",
        "Europe",
        "Japan",
        "World",
        "Germany",
        "France",
        "Spain",
        "Italy",
        "Korea",
        "Brazil",
        "Australia",
        "Asia",
        "Netherlands",
        "Sweden",
        "China",
        "Taiwan",
        "UK",
        "Canada",
        "En",
        "U",
        "E",
        "J",
    ];
    for t in &tags {
        let lower = t.to_ascii_lowercase();
        if let Some(n) = lower
            .strip_prefix("disc ")
            .or_else(|| lower.strip_prefix("disk "))
        {
            disc = n.split_whitespace().next().and_then(|n| n.parse().ok());
            continue;
        }
        if year.is_none() && t.len() == 4 && t.chars().all(|c| c.is_ascii_digit()) {
            let y: i64 = t.parse().unwrap_or(0);
            if (1970..=2030).contains(&y) {
                year = Some(y);
                continue;
            }
        }
        // Scene-style region codes: "(EUR-ESP)", "(USA)", "(JPN)".
        if region.is_none() {
            let code = t
                .split(['-', ',', ' '])
                .next()
                .unwrap_or("")
                .to_ascii_uppercase();
            let alias = match code.as_str() {
                "EUR" | "EU" | "PAL" => Some("Europe"),
                "US" if t.len() <= 6 => Some("USA"),
                "JPN" | "JAP" | "JP" => Some("Japan"),
                _ => None,
            };
            if let Some(r) = alias {
                region = Some(r.to_string());
                continue;
            }
        }
        if region.is_none() && t.split(',').map(str::trim).all(|p| REGIONS.contains(&p)) {
            region = Some(match t.as_str() {
                "U" => "USA".to_string(),
                "E" => "Europe".to_string(),
                "J" => "Japan".to_string(),
                _ => t.clone(),
            });
        }
    }

    // "Legend of Zelda, The - A Link to the Past" -> "The Legend of Zelda - A Link to the Past"
    let title = move_article(&base);
    ParsedName {
        title: if title.is_empty() {
            stem.to_string()
        } else {
            title
        },
        region,
        year,
        disc,
    }
}

/// Words that describe the dump, not the game.
fn is_junk_word(w: &str) -> bool {
    let l = w.to_ascii_lowercase();
    matches!(
        l.as_str(),
        "decrypted" | "encrypted" | "trimmed" | "untrimmed" | "dec" | "enc" | "cia" | "nds" | "3ds"
    ) || (l.starts_with("multi") && l[5..].chars().all(|c| c.is_ascii_digit()) && l.len() > 5)
}

/// Words of a title for fuzzy matching: lower case, apostrophes dropped ("Majora's" = "Majoras"),
/// split on anything that isn't a letter or digit, without dump noise.
pub fn title_words(s: &str) -> Vec<String> {
    let t = parse_title(s).title.to_lowercase().replace(['\'', '’'], "");
    let mut v: Vec<String> = t
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !is_junk_word(w))
        .map(str::to_string)
        .collect();
    v.sort();
    v.dedup();
    v
}

fn move_article(s: &str) -> String {
    for art in ["The", "A", "An"] {
        let pat = format!(", {art}");
        if let Some(idx) = s.find(&pat) {
            let after = &s[idx + pat.len()..];
            if after.is_empty() || after.starts_with(" -") || after.starts_with(':') {
                return format!("{art} {}{}", &s[..idx], after);
            }
        }
    }
    s.to_string()
}

/// Lower-case, alphanumeric-only form used to compare titles across sources.
pub fn normalize_title(s: &str) -> String {
    let p = parse_title(s).title.to_lowercase();
    let p = p.strip_prefix("the ").unwrap_or(&p).to_string();
    p.chars().filter(|c| c.is_alphanumeric()).collect()
}

#[derive(Debug, Clone)]
pub struct Identified {
    pub console: Option<&'static ConsoleDef>,
    /// For zip archives: the ROM entry inside that was identified.
    pub inner: Option<String>,
    /// How we decided, for the import report ("extension", "header", "folder", "archive").
    pub method: &'static str,
}

pub fn ext_of(p: &Path) -> String {
    p.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// Identify a file's console. Order: unique extension, header sniffing, folder hint.
pub fn identify(path: &Path) -> Identified {
    let ext = ext_of(path);
    if ext == "zip" {
        if let Some(found) = identify_zip(path) {
            return found;
        }
        return Identified {
            console: folder_hint(path, None),
            inner: None,
            method: "folder",
        };
    }
    if ext == "7z" {
        return Identified {
            console: folder_hint(path, None),
            inner: None,
            method: "folder",
        };
    }
    if let Some(c) = consoles::unique_owner(&ext) {
        return Identified {
            console: Some(c),
            inner: None,
            method: "extension",
        };
    }
    let accepting = consoles::accepting(&ext);
    if accepting.is_empty() {
        return Identified {
            console: None,
            inner: None,
            method: "none",
        };
    }
    if let Some(c) = sniff(path, &ext) {
        return Identified {
            console: Some(c),
            inner: None,
            method: "header",
        };
    }
    if let Some(c) = folder_hint(path, Some(&accepting)) {
        return Identified {
            console: Some(c),
            inner: None,
            method: "folder",
        };
    }
    Identified {
        console: None,
        inner: None,
        method: "none",
    }
}

/// Looks at the folder names above the file ("…/snes/…", "…/PlayStation/…").
pub fn folder_hint(
    path: &Path,
    allowed: Option<&[&'static ConsoleDef]>,
) -> Option<&'static ConsoleDef> {
    for comp in path.parent()?.components().rev() {
        let name = comp.as_os_str().to_string_lossy().to_lowercase();
        for c in consoles::CONSOLES {
            if allowed.map_or(true, |a| a.iter().any(|x| x.id == c.id))
                && (c.aliases.contains(&name.as_str())
                    || c.short.to_lowercase() == name
                    || c.name.to_lowercase() == name)
            {
                return Some(c);
            }
        }
    }
    None
}

fn read_at(f: &mut File, offset: u64, len: usize) -> Option<Vec<u8>> {
    f.seek(SeekFrom::Start(offset)).ok()?;
    let mut buf = vec![0u8; len];
    let n = f.read(&mut buf).ok()?;
    buf.truncate(n);
    Some(buf)
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// Header sniffing for extensions shared between consoles.
fn sniff(path: &Path, ext: &str) -> Option<&'static ConsoleDef> {
    match ext {
        "cue" | "m3u" | "gdi" => {
            let target = first_track(path)?;
            if target == path {
                return None;
            }
            let e = ext_of(&target);
            sniff(&target, &e).or_else(|| consoles::unique_owner(&e))
        }
        "pbp" => sniff_pbp(path),
        "chd" | "cso" => None,
        _ => sniff_image(path),
    }
}

fn sniff_image(path: &Path) -> Option<&'static ConsoleDef> {
    let mut f = File::open(path).ok()?;
    let size = f.metadata().ok()?.len();
    let head = read_at(&mut f, 0, 0x200)?;
    // Mega Drive cartridge: "SEGA" at 0x100.
    if head.len() >= 0x104 && &head[0x100..0x104] == b"SEGA" && size <= 16 * 1024 * 1024 {
        return consoles::by_id("md");
    }
    // Raw 2352-byte sector disc: sync pattern, then the system area at 0x10 (+16 header).
    let raw =
        head.len() >= 12 && head[0] == 0 && head[1..11].iter().all(|b| *b == 0xFF) && head[11] == 0;
    let sector0 = if raw {
        read_at(&mut f, 0x10, 0x100)?
    } else {
        head.clone()
    };
    if sector0.starts_with(b"SEGA SEGASATURN") {
        return consoles::by_id("saturn");
    }
    // ISO 9660 primary volume descriptor (sector 16): system identifier at +8.
    let pvd_off = if raw { 16 * 2352 + 16 } else { 16 * 2048 };
    let pvd = read_at(&mut f, pvd_off, 0x30)?;
    if pvd.len() >= 0x28 && &pvd[1..6] == b"CD001" {
        let sys = String::from_utf8_lossy(&pvd[8..40]).trim().to_string();
        if sys.starts_with("PSP GAME") {
            return consoles::by_id("psp");
        }
        if sys.starts_with("PLAYSTATION") {
            if size > 750 * 1024 * 1024 {
                return consoles::by_id("ps2");
            }
            // SYSTEM.CNF names BOOT2 on PS2 discs and BOOT on PS1 discs; it sits near the start.
            let probe = read_at(&mut f, 0, 4 * 1024 * 1024).unwrap_or_default();
            return if contains(&probe, b"BOOT2") {
                consoles::by_id("ps2")
            } else {
                consoles::by_id("psx")
            };
        }
        if sys.starts_with("SEGA") {
            return consoles::by_id("saturn");
        }
    }
    None
}

/// PSP EBOOTs vs PlayStation classics: a PS1 EBOOT's DATA.PSAR starts with PSISOIMG/PSTITLEIMG.
fn sniff_pbp(path: &Path) -> Option<&'static ConsoleDef> {
    let mut f = File::open(path).ok()?;
    let head = read_at(&mut f, 0, 40)?;
    if head.len() < 40 || &head[0..4] != b"\0PBP" {
        return None;
    }
    let psar = u32::from_le_bytes([head[36], head[37], head[38], head[39]]) as u64;
    let magic = read_at(&mut f, psar, 8)?;
    if magic.starts_with(b"PSISOIMG") || magic.starts_with(b"PSTITLEI") {
        consoles::by_id("psx")
    } else {
        consoles::by_id("psp")
    }
}

/// The first data file a cue/gdi/m3u points at.
pub fn first_track(path: &Path) -> Option<PathBuf> {
    referenced_files(path).into_iter().next()
}

/// Every file a cue/gdi/m3u playlist references (so tracks are not imported as games).
pub fn referenced_files(path: &Path) -> Vec<PathBuf> {
    let ext = ext_of(path);
    let Ok(text) = std::fs::read_to_string(path) else {
        return vec![];
    };
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let name = match ext.as_str() {
            "cue" => {
                if !line.to_ascii_uppercase().starts_with("FILE") {
                    continue;
                }
                match (line.find('"'), line.rfind('"')) {
                    (Some(a), Some(b)) if b > a => line[a + 1..b].to_string(),
                    _ => line.split_whitespace().nth(1).unwrap_or("").to_string(),
                }
            }
            "gdi" => {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() < 5 {
                    continue;
                }
                if let (Some(a), Some(b)) = (line.find('"'), line.rfind('"')) {
                    if b > a {
                        line[a + 1..b].to_string()
                    } else {
                        parts[4].to_string()
                    }
                } else {
                    parts[4].to_string()
                }
            }
            "m3u" => {
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                line.to_string()
            }
            _ => continue,
        };
        if !name.is_empty() {
            out.push(dir.join(name));
        }
    }
    out
}

fn identify_zip(path: &Path) -> Option<Identified> {
    let f = File::open(path).ok()?;
    let mut z = zip::ZipArchive::new(f).ok()?;
    let mut best: Option<(String, &'static ConsoleDef, &'static str)> = None;
    for i in 0..z.len() {
        let Ok(mut entry) = z.by_index(i) else {
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let Ok(name) = entry.name().map(|n| n.to_string()) else {
            continue;
        };
        let ext = ext_of(Path::new(&name));
        if let Some(c) = consoles::unique_owner(&ext) {
            return Some(Identified {
                console: Some(c),
                inner: Some(name),
                method: "archive",
            });
        }
        if ext == "bin" && entry.size() <= 16 * 1024 * 1024 && best.is_none() {
            let mut head = vec![0u8; 0x104];
            if entry.read_exact(&mut head).is_ok() && &head[0x100..0x104] == b"SEGA" {
                best = Some((name, consoles::by_id("md")?, "archive"));
            }
        }
    }
    best.map(|(n, c, m)| Identified {
        console: Some(c),
        inner: Some(n),
        method: m,
    })
}

/// Read the ROM bytes (from inside a zip when `inner` is set). Only used for small cartridge ROMs.
pub fn read_rom(path: &Path, inner: Option<&str>) -> Result<Vec<u8>> {
    if let Some(inner) = inner {
        let mut z = zip::ZipArchive::new(File::open(path)?)?;
        let mut e = z.by_name(inner)?;
        let mut buf = Vec::with_capacity(e.size() as usize);
        e.read_to_end(&mut buf)?;
        return Ok(buf);
    }
    Ok(std::fs::read(path)?)
}

/// Duplicate-detection fingerprint. Full CRC32 for normal files; a fast sampled CRC for disc
/// images above 256 MB so scanning a PS2 folder doesn't read hundreds of gigabytes.
pub fn fingerprint(path: &Path, inner: Option<&str>) -> Result<(String, u64)> {
    if let Some(inner) = inner {
        let mut z = zip::ZipArchive::new(File::open(path)?)?;
        let e = z.by_name(inner)?;
        // Zip entries carry their CRC32 already: no need to decompress.
        return Ok((format!("crc:{:08x}", e.crc32()), e.size()));
    }
    let mut f = File::open(path)?;
    let size = f.metadata()?.len();
    let mut h = crc32fast::Hasher::new();
    if size <= FULL_HASH_LIMIT {
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
        }
        Ok((format!("crc:{:08x}", h.finalize()), size))
    } else {
        let chunk = 4 << 20;
        let a = read_at(&mut f, 0, chunk).unwrap_or_default();
        let b = read_at(&mut f, size.saturating_sub(chunk as u64), chunk).unwrap_or_default();
        h.update(&a);
        h.update(&b);
        Ok((format!("fast:{:08x}:{size}", h.finalize()), size))
    }
}

/// RetroAchievements hash for cartridge systems, following rcheevos' rules:
/// NES strips the iNES header, SNES strips a 512-byte copier header, N64 is normalised to
/// big-endian (.z64), Lynx strips its 64-byte header; everything else hashes the whole file.
pub fn ra_hash(
    console: &ConsoleDef,
    path: &Path,
    inner: Option<&str>,
    size: u64,
) -> Option<String> {
    if !console.ra_hashable || size > RA_HASH_LIMIT {
        return None;
    }
    let mut data = read_rom(path, inner).ok()?;
    match console.id {
        "nes" => {
            if data.len() > 16 && (&data[0..4] == b"NES\x1a" || &data[0..4] == b"FDS\x1a") {
                data.drain(0..16);
            }
        }
        "snes" => {
            if data.len() % 8192 == 512 {
                data.drain(0..512);
            }
        }
        "n64" => normalize_n64(&mut data),
        "lynx" if data.len() > 64 && &data[0..4] == b"LYNX" => {
            data.drain(0..64);
        }
        _ => {}
    }
    let mut h = Md5::new();
    h.update(&data);
    Some(format!("{:x}", h.finalize()))
}

fn normalize_n64(data: &mut [u8]) {
    if data.len() < 4 {
        return;
    }
    match data[0] {
        0x80 => {}                                                   // .z64 big-endian
        0x37 => data.chunks_exact_mut(2).for_each(|c| c.swap(0, 1)), // .v64 byte-swapped
        0x40 => data.chunks_exact_mut(4).for_each(|c| c.reverse()),  // .n64 little-endian
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_no_intro_names() {
        let p = parse_title("Legend of Zelda, The - A Link to the Past (USA)");
        assert_eq!(p.title, "The Legend of Zelda - A Link to the Past");
        assert_eq!(p.region.as_deref(), Some("USA"));
        let p = parse_title("Final Fantasy VII (USA) (Disc 2)");
        assert_eq!(p.title, "Final Fantasy VII");
        assert_eq!(p.disc, Some(2));
        let p = parse_title("Sonic the Hedgehog (USA, Europe) [!]");
        assert_eq!(p.title, "Sonic the Hedgehog");
        assert_eq!(p.region.as_deref(), Some("USA, Europe"));
        let p = parse_title("my_homebrew_game");
        assert_eq!(p.title, "my homebrew game");
        let p = parse_title("Tetris (1989) (Japan)");
        assert_eq!(p.year, Some(1989));
        assert_eq!(p.region.as_deref(), Some("Japan"));
    }

    #[test]
    fn cleans_scene_and_dump_names() {
        let p = parse_title(
            "The Legend of Zelda - Ocarina of Time 3D (EUR-ESP) Multi5 (Rev 1) Decrypted",
        );
        assert_eq!(p.title, "The Legend of Zelda - Ocarina of Time 3D");
        assert_eq!(p.region.as_deref(), Some("Europe"));
        let p = parse_title("The Legend of Zelda Majoras Mask 3D (EUR-ESP) Multi5 Decrypted");
        assert_eq!(p.title, "The Legend of Zelda Majoras Mask 3D");
        let p = parse_title("4527_Legend_of_Zelda_Spirit_Tracks,_The_USM3XenoPhobia");
        assert!(p.title.starts_with("Legend of Zelda Spirit Tracks"));
        assert_eq!(
            title_words("Legend of Zelda, The - Majora's Mask 3D (Europe) (En,Fr,De,Es,It)"),
            title_words("The Legend of Zelda Majoras Mask 3D (EUR-ESP) Multi5 Decrypted")
        );
    }

    #[test]
    fn normalizes_titles() {
        assert_eq!(
            normalize_title("Legend of Zelda, The (USA)"),
            normalize_title("The Legend of Zelda")
        );
        assert_eq!(normalize_title("Super Mario World"), "supermarioworld");
    }

    #[test]
    fn identifies_by_extension_header_and_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let sfc = tmp.path().join("Game (USA).sfc");
        std::fs::write(&sfc, [0u8; 64]).unwrap();
        assert_eq!(identify(&sfc).console.unwrap().id, "snes");

        let n3ds = tmp.path().join("Fire Emblem - Awakening (USA).3ds");
        std::fs::write(&n3ds, [0u8; 64]).unwrap();
        assert_eq!(identify(&n3ds).console.unwrap().id, "3ds");

        let mut md = vec![0u8; 0x200];
        md[0x100..0x104].copy_from_slice(b"SEGA");
        let bin = tmp.path().join("Sonic.bin");
        std::fs::write(&bin, &md).unwrap();
        assert_eq!(identify(&bin).console.unwrap().id, "md");

        let dir = tmp.path().join("psx");
        std::fs::create_dir_all(&dir).unwrap();
        let chd = dir.join("Game.chd");
        std::fs::write(&chd, [0u8; 16]).unwrap();
        let id = identify(&chd);
        assert_eq!(id.console.unwrap().id, "psx");
        assert_eq!(id.method, "folder");

        let unknown = tmp.path().join("Mystery.chd");
        std::fs::write(&unknown, [0u8; 16]).unwrap();
        assert!(identify(&unknown).console.is_none());
    }

    #[test]
    fn identifies_rom_inside_zip_and_uses_entry_crc() {
        let tmp = tempfile::tempdir().unwrap();
        let zp = tmp.path().join("Metroid (USA).zip");
        let mut z = zip::ZipWriter::new(File::create(&zp).unwrap());
        z.start_file(
            "Metroid (USA).nes",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        z.write_all(b"NES\x1a0123456789ABrom-bytes").unwrap();
        z.finish().unwrap();
        let id = identify(&zp);
        assert_eq!(id.console.unwrap().id, "nes");
        assert_eq!(id.inner.as_deref(), Some("Metroid (USA).nes"));
        let (fp, size) = fingerprint(&zp, id.inner.as_deref()).unwrap();
        assert!(fp.starts_with("crc:"));
        assert_eq!(size, 25);
    }

    #[test]
    fn ra_hash_strips_ines_header() {
        let tmp = tempfile::tempdir().unwrap();
        let with = tmp.path().join("a.nes");
        let without = tmp.path().join("b.nes");
        let body = b"PRG-ROM-CONTENT";
        let mut h = b"NES\x1a".to_vec();
        h.extend_from_slice(&[0u8; 12]);
        h.extend_from_slice(body);
        std::fs::write(&with, &h).unwrap();
        std::fs::write(&without, body).unwrap();
        let nes = consoles::by_id("nes").unwrap();
        assert_eq!(
            ra_hash(nes, &with, None, 31),
            ra_hash(nes, &without, None, 15)
        );
    }

    #[test]
    fn cue_references_are_listed() {
        let tmp = tempfile::tempdir().unwrap();
        let cue = tmp.path().join("Game.cue");
        std::fs::write(&cue, "FILE \"Game (Track 1).bin\" BINARY\n  TRACK 01 MODE2/2352\nFILE \"Game (Track 2).bin\" BINARY\n").unwrap();
        let refs = referenced_files(&cue);
        assert_eq!(refs.len(), 2);
        assert!(refs[1].ends_with("Game (Track 2).bin"));
    }
}
