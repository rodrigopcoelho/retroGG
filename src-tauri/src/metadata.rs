//! Cover art and game details. Covers come from the libretro-thumbnails project (named after
//! No-Intro/Redump file names); details come from RetroAchievements when an account is
//! connected. Everything is optional: offline, games keep their designed blank labels.

use crate::achievements::{self, Client};
use crate::consoles::{self, ConsoleDef};
use crate::db::{self, AutoMeta, Game};
use crate::error::Result;
use crate::identify;
use crate::paths::Paths;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::time::Duration;

const THUMBS: &str = "https://thumbnails.libretro.com";
/// The same thumbnails, mirrored on GitHub (one repository per system, spaces as underscores).
const THUMBS_MIRROR: &str = "https://raw.githubusercontent.com/libretro-thumbnails";

fn http() -> &'static reqwest::blocking::Client {
    static CLIENT: std::sync::OnceLock<reqwest::blocking::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::blocking::Client::builder()
            .user_agent(concat!("retroGG/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_default()
    })
}

/// libretro-thumbnails replaces these characters with `_` in file names.
pub fn thumb_name(name: &str) -> String {
    name.chars()
        .map(|c| if "&*/:`<>?\\|\"".contains(c) { '_' } else { c })
        .collect()
}

fn kind_folder(kind: &str) -> &'static str {
    match kind {
        "title" => "Named_Titles",
        "snap" => "Named_Snaps",
        _ => "Named_Boxarts",
    }
}

/// Names to try, best first: the exact file name, then the title with common region tags.
pub fn thumb_candidates(g: &Game) -> Vec<String> {
    let stem = g
        .inner_name
        .as_deref()
        .and_then(|n| Path::new(n).file_stem())
        .or_else(|| Path::new(&g.file_name).file_stem())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut v = vec![stem.clone()];
    // Drop dump tags like [!] or (Rev 1) but keep the region.
    let clean: String = {
        let mut out = String::new();
        let mut depth = 0;
        for ch in stem.chars() {
            match ch {
                '[' => depth += 1,
                ']' if depth > 0 => depth -= 1,
                _ if depth == 0 => out.push(ch),
                _ => {}
            }
        }
        out.trim().to_string()
    };
    v.push(clean);
    let title = g.title.as_str();
    let no_intro_title = to_no_intro_order(title);
    for t in [title.to_string(), no_intro_title] {
        if let Some(r) = &g.region {
            v.push(format!("{t} ({r})"));
        }
        for r in [
            "USA",
            "USA, Europe",
            "World",
            "Europe",
            "Japan",
            "Japan, USA",
        ] {
            v.push(format!("{t} ({r})"));
        }
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|x| !x.is_empty() && seen.insert(x.clone()));
    v
}

/// "The Legend of Zelda - X" -> "Legend of Zelda, The - X" (how No-Intro names sort).
fn to_no_intro_order(title: &str) -> String {
    for art in ["The ", "A ", "An "] {
        if let Some(rest) = title.strip_prefix(art) {
            let (head, tail) = match rest.find(" - ") {
                Some(i) => (&rest[..i], &rest[i..]),
                None => (rest, ""),
            };
            return format!("{head}, {}{tail}", art.trim());
        }
    }
    title.to_string()
}

fn download(client: &reqwest::blocking::Client, url: &str, dest: &Path) -> bool {
    let Ok(resp) = client.get(url).send() else {
        return false;
    };
    if !resp.status().is_success() {
        return false;
    }
    let is_image = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|t| t.starts_with("image/"));
    let Ok(bytes) = resp.bytes() else {
        return false;
    };
    if !is_image || bytes.len() < 512 || bytes.len() > 25 * 1024 * 1024 {
        return false;
    }
    save_cover(&bytes, dest)
}

/// Largest cover size kept on disk. Box art is shown at most ~300 px wide, so storing the
/// 1–2 MP originals would only cost disk space and decode memory (≈ 4 bytes per pixel).
const COVER_MAX: (u32, u32) = (420, 560);

/// Decodes a downloaded image (rejecting anything that isn't a real PNG/JPEG), shrinks it to
/// fit COVER_MAX and stores it as a JPEG via a temp file.
pub fn save_cover(bytes: &[u8], dest: &Path) -> bool {
    let Ok(img) = image::load_from_memory(bytes) else {
        return false;
    };
    let img = if img.width() > COVER_MAX.0 || img.height() > COVER_MAX.1 {
        img.resize(
            COVER_MAX.0,
            COVER_MAX.1,
            image::imageops::FilterType::Triangle,
        )
    } else {
        img
    };
    let tmp = dest.with_extension("part");
    let ok = std::fs::File::create(&tmp)
        .ok()
        .map(std::io::BufWriter::new)
        .and_then(|mut w| {
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut w, 86)
                .encode_image(&img.to_rgb8())
                .ok()
        })
        .is_some();
    if ok && std::fs::rename(&tmp, dest).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(&tmp);
    false
}

/// The real list of cover names for one system, read from the libretro-thumbnails repository
/// on GitHub: one request per system and cover style, cached for a week, and a stale copy is used
/// when offline. Matching against real names is what makes renamed or scene-named ROMs work.
pub fn thumb_index(paths: &Paths, c: &ConsoleDef, kind: &str) -> Option<Vec<String>> {
    let repo = c.thumb_system.replace(' ', "_");
    let folder = kind_folder(kind);
    let dir = paths.metadata.join("thumbs");
    let cache = dir.join(format!("{repo}.{folder}.json"));
    let read = || {
        std::fs::read(&cache)
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok())
    };
    let fresh = std::fs::metadata(&cache)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < Duration::from_secs(7 * 24 * 3600));
    if fresh {
        if let Some(v) = read() {
            return Some(v);
        }
    }
    let url = format!(
        "https://api.github.com/repos/libretro-thumbnails/{repo}/git/trees/master?recursive=1"
    );
    let prefix = format!("{folder}/");
    let fetched: Option<Vec<String>> = http()
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .ok()
        .filter(|r| r.status().is_success())
        .and_then(|r| r.json::<serde_json::Value>().ok())
        .map(|v| {
            v["tree"]
                .as_array()
                .map(|t| {
                    t.iter()
                        .filter_map(|e| e["path"].as_str())
                        .filter_map(|p| p.strip_prefix(&prefix))
                        .filter_map(|n| n.strip_suffix(".png"))
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        })
        .filter(|v: &Vec<String>| !v.is_empty());
    match fetched {
        Some(v) => {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(&cache, serde_json::to_vec(&v).unwrap_or_default());
            Some(v)
        }
        None => read(),
    }
}

const STOP_WORDS: &[&str] = &["the", "of", "a", "an", "and", "to", "in", "on", "for"];

/// Picks the libretro name that best fits a ROM. Every word of the candidate's title must appear in
/// the ROM's name, the candidate must explain most of the ROM's meaningful words, and among those
/// the most specific title wins, then the ROM's own region, then USA/World/Europe/Japan; demos,
/// kiosks and prototypes come last.
pub fn best_match<'a>(
    names: &'a [String],
    sources: &[&str],
    region: Option<&str>,
) -> Option<&'a String> {
    let source_words: Vec<std::collections::HashSet<String>> = sources
        .iter()
        .map(|s| identify::title_words(s).into_iter().collect())
        .filter(|w: &std::collections::HashSet<String>| !w.is_empty())
        .collect();
    if source_words.is_empty() {
        return None;
    }
    let have: std::collections::HashSet<&String> = source_words.iter().flatten().collect();
    let meaningful = |ws: &std::collections::HashSet<String>| {
        ws.iter()
            .filter(|w| !STOP_WORDS.contains(&w.as_str()))
            .count()
    };
    let mut best: Option<(&String, (usize, i32))> = None;
    for n in names {
        let want = identify::title_words(n);
        if want.is_empty() || !want.iter().all(|w| have.contains(w)) {
            continue;
        }
        let hits = want
            .iter()
            .filter(|w| !STOP_WORDS.contains(&w.as_str()))
            .count();
        // Coverage of the best-explained source must be at least 60%.
        let covered = source_words.iter().any(|ws| {
            let m = meaningful(ws);
            m > 0 && hits * 10 >= m * 6
        });
        if !covered {
            continue;
        }
        let lower = n.to_lowercase();
        let mut pref = 0i32;
        if let Some(r) = region {
            if lower.contains(&format!("({}", r.to_lowercase())) {
                pref += 8;
            }
        }
        pref += if lower.contains("(usa") || lower.contains("(world") {
            3
        } else if lower.contains("(europe") {
            2
        } else if lower.contains("(japan") {
            1
        } else {
            0
        };
        if [
            "(demo", "(kiosk", "(beta", "(proto", "(promo", "(sample", "preview",
        ]
        .iter()
        .any(|t| lower.contains(t))
        {
            pref -= 20;
        }
        let key = (want.len(), pref);
        if best.map_or(true, |(_, k)| key > k) {
            best = Some((n, key));
        }
    }
    best.map(|(n, _)| n)
}

/// Downloads `name` from a thumbnails folder. Some libretro thumbnails are symlinks: GitHub then
/// returns the link's target as text, which is followed once.
fn download_named(client: &reqwest::blocking::Client, base: &str, name: &str, dest: &Path) -> bool {
    let url = format!("{base}/{}.png", urlencoding::encode(&thumb_name(name)));
    if download(client, &url, dest) {
        return true;
    }
    let Ok(resp) = client.get(&url).send() else {
        return false;
    };
    if !resp.status().is_success() {
        return false;
    }
    let target = resp.text().unwrap_or_default();
    let target = target.trim();
    if target.len() > 300 || !target.ends_with(".png") {
        return false;
    }
    let (dir, file) = match target.rsplit_once('/') {
        Some((d, f)) => (format!("{base}/{d}"), f),
        None => (base.to_string(), target),
    };
    download(
        client,
        &format!("{dir}/{}", urlencoding::encode(file)),
        dest,
    )
}

pub struct Cover {
    pub path: PathBuf,
    /// The libretro name the cover was found under (an official No-Intro/Redump name).
    pub matched: Option<String>,
}

pub fn fetch_cover(
    paths: &Paths,
    g: &Game,
    c: &ConsoleDef,
    kind: &str,
    ra_box_art: Option<&str>,
) -> Option<Cover> {
    let dir = paths.cover_dir(c);
    std::fs::create_dir_all(&dir).ok()?;
    let dest = dir.join(format!("{}.jpg", g.id));
    let client = http();
    let mirror = format!(
        "{THUMBS_MIRROR}/{}/master/{}",
        urlencoding::encode(&c.thumb_system.replace(' ', "_")),
        kind_folder(kind)
    );
    let primary = format!(
        "{THUMBS}/{}/{}",
        urlencoding::encode(c.thumb_system),
        kind_folder(kind)
    );
    let stem = g
        .inner_name
        .as_deref()
        .and_then(|n| Path::new(n).file_stem())
        .or_else(|| Path::new(&g.file_name).file_stem())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();

    // 1. Match against the real list of names.
    if let Some(index) = thumb_index(paths, c, kind) {
        if let Some(name) = best_match(&index, &[&stem, &g.title], g.region.as_deref()) {
            for base in [&mirror, &primary] {
                if download_named(client, base, name, &dest) {
                    return Some(Cover {
                        path: dest,
                        matched: Some(name.clone()),
                    });
                }
            }
        }
    }
    // 2. No list (offline, rate-limited): guess exact names.
    for base in [&mirror, &primary] {
        for name in thumb_candidates(g) {
            if download_named(client, base, &name, &dest) {
                return Some(Cover {
                    path: dest,
                    matched: None,
                });
            }
        }
    }
    // 3. RetroAchievements' box art.
    if let Some(url) = ra_box_art {
        if download(client, url, &dest) {
            return Some(Cover {
                path: dest,
                matched: None,
            });
        }
    }
    None
}

/// Fill in what's missing for one game. Returns true if anything changed.
pub fn enrich(
    conn: &std::sync::Mutex<Connection>,
    paths: &Paths,
    game_id: i64,
    fetch_covers: bool,
    cover_kind: &str,
    ra: Option<&Client>,
) -> Result<bool> {
    let g = { db::game(&conn.lock().unwrap(), game_id)? };
    let Some(c) = consoles::by_id(&g.console_id) else {
        return Ok(false);
    };

    let mut meta = AutoMeta {
        title: None,
        region: None,
        year: None,
        developer: None,
        publisher: None,
        genre: None,
        cover_path: None,
        ra_game_id: None,
    };
    let mut box_art = None;
    if let Some(client) = ra {
        let ra_id = match g.ra_game_id {
            Some(id) => Some(id),
            None => client
                .game_list(c, &paths.metadata.join("ra"))
                .ok()
                .and_then(|list| achievements::match_game(&list, g.ra_hash.as_deref(), &g.title)),
        };
        if let Some(id) = ra_id {
            meta.ra_game_id = Some(id);
            if let Ok(p) = client.game_progress(id) {
                meta.developer = p.developer.clone();
                meta.publisher = p.publisher.clone();
                meta.genre = p.genre.clone();
                meta.year = p.released.as_deref().and_then(parse_year);
                box_art = p.box_art_url.clone();
                let cache = serde_json::to_string(&p)?;
                db::set_ra_progress(
                    &conn.lock().unwrap(),
                    game_id,
                    p.total,
                    p.unlocked,
                    p.unlocked_hardcore,
                    Some(p.points_earned),
                    Some(&cache),
                )?;
            }
        }
    }
    let has_cover = g
        .cover_path
        .as_deref()
        .is_some_and(|p| Path::new(p).exists());
    if fetch_covers && !has_cover {
        if let Some(cover) = fetch_cover(paths, &g, c, cover_kind, box_art.as_deref()) {
            meta.cover_path = Some(cover.path.display().to_string());
            // An official name is a better title than a scene file name.
            if let Some(name) = cover.matched {
                let p = identify::parse_title(&name);
                meta.title = Some(p.title);
                meta.region = p.region;
            }
        }
    }
    db::apply_auto_meta(&conn.lock().unwrap(), game_id, &meta)?;
    Ok(meta.cover_path.is_some()
        || meta.ra_game_id.is_some()
        || meta.developer.is_some()
        || meta.title.is_some())
}

/// "1991-11-21", "November 21, 1991", "1991" -> 1991.
pub fn parse_year(s: &str) -> Option<i64> {
    s.split(|c: char| !c.is_ascii_digit())
        .filter(|p| p.len() == 4)
        .filter_map(|p| p.parse::<i64>().ok())
        .find(|y| (1970..=2035).contains(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(file: &str, title: &str, region: Option<&str>) -> Game {
        let c = db::open_memory().unwrap();
        let id = db::insert_game(
            &c,
            &db::NewGame {
                path: "/x",
                inner_name: None,
                file_name: file,
                console_id: "snes",
                title,
                region,
                year: None,
                size: 1,
                fingerprint: "f",
                ra_hash: None,
                needs_review: false,
            },
        )
        .unwrap();
        db::game(&c, id).unwrap()
    }

    #[test]
    fn thumbnail_names_follow_libretro_rules() {
        assert_eq!(thumb_name("Pokemon: Red/Blue?"), "Pokemon_ Red_Blue_");
        let g = game(
            "Legend of Zelda, The - A Link to the Past (USA) [!].sfc",
            "The Legend of Zelda - A Link to the Past",
            Some("USA"),
        );
        let c = thumb_candidates(&g);
        assert_eq!(c[0], "Legend of Zelda, The - A Link to the Past (USA) [!]");
        assert_eq!(c[1], "Legend of Zelda, The - A Link to the Past (USA)");
        assert!(c.contains(&"Legend of Zelda, The - A Link to the Past (Europe)".to_string()));
    }

    #[test]
    fn matches_scene_named_roms_to_real_names() {
        let names: Vec<String> = [
            "Legend of Zelda, The - Majora's Mask 3D (Europe) (En,Fr,De,Es,It)",
            "Legend of Zelda, The - Majora's Mask 3D (USA) (En,Fr,Es)",
            "Legend of Zelda, The - Ocarina of Time 3D (Europe) (En,Fr,De,Es,It) (Rev 1)",
            "Legend of Zelda, The - Ocarina of Time 3D (USA) (En,Fr,Es)",
            "Legend of Zelda, The - Spirit Tracks (Europe) (En,Fr,De,Es,It) (Demo) (Kiosk)",
            "Legend of Zelda, The - Spirit Tracks (USA, Australia) (En,Fr,Es)",
            "Legend of Zelda, The - Phantom Hourglass (USA) (En,Fr,Es)",
            "The Legend of Zelda (USA)",
        ]
        .map(String::from)
        .to_vec();
        let pick = |stem: &str| {
            let p = identify::parse_title(stem);
            best_match(&names, &[stem, &p.title], p.region.as_deref()).cloned()
        };
        assert_eq!(
            pick("The Legend of Zelda Majoras Mask 3D (EUR-ESP) Multi5 Decrypted").as_deref(),
            Some("Legend of Zelda, The - Majora's Mask 3D (Europe) (En,Fr,De,Es,It)")
        );
        assert_eq!(
            pick("The Legend of Zelda - Ocarina of Time 3D (EUR-ESP) Multi5 (Rev 1) Decrypted")
                .as_deref(),
            Some("Legend of Zelda, The - Ocarina of Time 3D (Europe) (En,Fr,De,Es,It) (Rev 1)")
        );
        assert_eq!(
            pick("4527_Legend_of_Zelda_Spirit_Tracks,_The_USM3XenoPhobia").as_deref(),
            Some("Legend of Zelda, The - Spirit Tracks (USA, Australia) (En,Fr,Es)")
        );
        // Only a vague overlap: no cover rather than the wrong one.
        assert_eq!(pick("Zelda Collection Homebrew Edition"), None);
        assert_eq!(
            identify::parse_title(
                "Legend of Zelda, The - Spirit Tracks (USA, Australia) (En,Fr,Es)"
            )
            .title,
            "The Legend of Zelda - Spirit Tracks"
        );
    }

    /// Live check against libretro-thumbnails (network): `cargo test -- --ignored live_covers`.
    #[test]
    #[ignore]
    fn live_covers() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::at(tmp.path().join("retroGG"));
        paths.ensure().unwrap();
        let conn = std::sync::Mutex::new(db::open_memory().unwrap());
        for (console, file) in [
            (
                "3ds",
                "The Legend of Zelda - Ocarina of Time 3D (EUR-ESP) Multi5 (Rev 1) Decrypted.3ds",
            ),
            (
                "3ds",
                "The Legend of Zelda Majoras Mask 3D (EUR-ESP) Multi5 Decrypted.3ds",
            ),
            (
                "nds",
                "4527_Legend_of_Zelda_Spirit_Tracks,_The_USM3XenoPhobia.nds",
            ),
        ] {
            let p = identify::parse_title(Path::new(file).file_stem().unwrap().to_str().unwrap());
            let id = db::insert_game(
                &conn.lock().unwrap(),
                &db::NewGame {
                    path: file,
                    inner_name: None,
                    file_name: file,
                    console_id: console,
                    title: &p.title,
                    region: p.region.as_deref(),
                    year: None,
                    size: 1,
                    fingerprint: file,
                    ra_hash: None,
                    needs_review: false,
                },
            )
            .unwrap();
            enrich(&conn, &paths, id, true, "boxart", None).unwrap();
            let g = db::game(&conn.lock().unwrap(), id).unwrap();
            println!(
                "{file}\n  -> {} | {:?} | cover: {:?}",
                g.title, g.region, g.cover_path
            );
            assert!(g.cover_path.is_some(), "no cover for {file}");
        }
    }

    #[test]
    fn covers_are_shrunk_and_junk_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let big = image::RgbImage::from_pixel(1200, 1600, image::Rgb([200, 30, 30]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(big)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let dest = tmp.path().join("1.jpg");
        assert!(save_cover(&png, &dest));
        let out = image::open(&dest).unwrap();
        assert!(out.width() <= COVER_MAX.0 && out.height() <= COVER_MAX.1);
        assert!(!save_cover(
            b"<html>not an image</html>",
            &tmp.path().join("2.jpg")
        ));
        assert!(!tmp.path().join("2.jpg").exists());
        assert!(!tmp.path().join("2.part").exists());
    }

    #[test]
    fn years_parse_from_ra_dates() {
        assert_eq!(parse_year("1991-11-21"), Some(1991));
        assert_eq!(parse_year("November 21, 1991"), Some(1991));
        assert_eq!(parse_year("n/a"), None);
    }
}
