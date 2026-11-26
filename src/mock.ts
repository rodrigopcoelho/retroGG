// Demo library for browser previews. Mirrors the Rust commands' behaviour closely enough to
// exercise every screen: covers, blank labels, unidentified files, achievements, saves.

import type { Api } from './api';
import type { Boot, ConsoleDef, Game, GameDetail, GameProgress, Settings, ImportReport, Backup } from './types';

const C = (id: string, name: string, short: string, family: ConsoleDef['family'], color: string, year: number, cores: string[], thumb: string, raId: number | null, bios: string | null = null): ConsoleDef => ({
  id, name, short, family, folder: `${family}/${short}`, extensions: [], sharedExtensions: [], cores, raId, thumbSystem: thumb, color, year, bios, raHashable: true,
});

const consoles: ConsoleDef[] = [
  C('nes', 'Nintendo Entertainment System', 'NES', 'Nintendo', '#c8c4bc', 1983, ['mesen', 'nestopia', 'fceumm'], 'Nintendo - Nintendo Entertainment System', 7),
  C('snes', 'Super Nintendo', 'SNES', 'Nintendo', '#8a7fd1', 1990, ['snes9x', 'bsnes', 'snes9x2010'], 'Nintendo - Super Nintendo Entertainment System', 3),
  C('gb', 'Game Boy', 'Game Boy', 'Nintendo', '#a3b86a', 1989, ['gambatte', 'sameboy', 'mgba'], 'Nintendo - Game Boy', 4),
  C('gbc', 'Game Boy Color', 'Game Boy Color', 'Nintendo', '#d9a43b', 1998, ['gambatte', 'sameboy', 'mgba'], 'Nintendo - Game Boy Color', 6),
  C('gba', 'Game Boy Advance', 'Game Boy Advance', 'Nintendo', '#6c6fe0', 2001, ['mgba', 'vba_next', 'gpsp'], 'Nintendo - Game Boy Advance', 5),
  C('n64', 'Nintendo 64', 'Nintendo 64', 'Nintendo', '#55a36b', 1996, ['mupen64plus_next', 'parallel_n64'], 'Nintendo - Nintendo 64', 2),
  C('nds', 'Nintendo DS', 'Nintendo DS', 'Nintendo', '#b9c0cc', 2004, ['melondsds', 'melonds', 'desmume'], 'Nintendo - Nintendo DS', 18),
  C('3ds', 'Nintendo 3DS', 'Nintendo 3DS', 'Nintendo', '#d1495b', 2011, ['azahar', 'citra', 'citra_canary'], 'Nintendo - Nintendo 3DS', 62, '3DS games must be decrypted dumps (.3ds, .cci, .cxi). Some games also need system files from your own 3DS in RetroArch’s system folder.'),
  C('sms', 'Master System', 'Master System', 'Sega', '#e2533f', 1985, ['genesis_plus_gx', 'picodrive'], 'Sega - Master System - Mark III', 11),
  C('md', 'Mega Drive / Genesis', 'Mega Drive', 'Sega', '#4a90e2', 1988, ['genesis_plus_gx', 'picodrive', 'blastem'], 'Sega - Mega Drive - Genesis', 1),
  C('gg', 'Game Gear', 'Game Gear', 'Sega', '#e8a33d', 1990, ['genesis_plus_gx', 'picodrive'], 'Sega - Game Gear', 15),
  C('saturn', 'Sega Saturn', 'Saturn', 'Sega', '#9aa0ad', 1994, ['mednafen_saturn', 'yabasanshiro', 'kronos'], 'Sega - Saturn', 39, 'Saturn games need the Saturn BIOS (sega_101.bin or mpr-17933.bin) in RetroArch’s system folder.'),
  C('dc', 'Dreamcast', 'Dreamcast', 'Sega', '#f08a3c', 1998, ['flycast'], 'Sega - Dreamcast', 40, 'Dreamcast games run best with dc_boot.bin and dc_flash.bin in RetroArch’s system/dc folder.'),
  C('psx', 'PlayStation', 'PlayStation', 'Sony', '#b0b6c3', 1994, ['swanstation', 'mednafen_psx_hw', 'pcsx_rearmed'], 'Sony - PlayStation', 12, 'PlayStation games need a BIOS such as scph5501.bin in RetroArch’s system folder.'),
  C('ps2', 'PlayStation 2', 'PlayStation 2', 'Sony', '#3f6fd8', 2000, ['pcsx2'], 'Sony - PlayStation 2', 21, 'PlayStation 2 games need a PS2 BIOS in RetroArch’s system/pcsx2/bios folder.'),
  C('psp', 'PlayStation Portable', 'PSP', 'Sony', '#d6d9e0', 2004, ['ppsspp'], 'Sony - PlayStation Portable', 41),
  C('pce', 'PC Engine / TurboGrafx-16', 'PC Engine', 'Other', '#d0634f', 1987, ['mednafen_pce_fast'], 'NEC - PC Engine - TurboGrafx 16', 8),
];

const DAY = 86400;
const now = Math.floor(Date.now() / 1000);

type Seed = [console: string, file: string, title: string, year: number | null, dev: string | null, pub: string | null, genre: string | null, extra?: Partial<Game>];

const seeds: Seed[] = [
  ['snes', 'Super Mario World (USA).sfc', 'Super Mario World', 1990, 'Nintendo EAD', 'Nintendo', 'Platformer', { favorite: true, lastPlayed: now - 3600 * 5, playtime: 14 * 3600, raGameId: 228, raTotal: 96, raUnlocked: 61, raUnlockedHc: 0, raPoints: 520 }],
  ['snes', 'Legend of Zelda, The - A Link to the Past (USA).sfc', 'The Legend of Zelda - A Link to the Past', 1991, 'Nintendo EAD', 'Nintendo', 'Action-Adventure', { favorite: true, completed: true, lastPlayed: now - 9 * DAY, playtime: 22 * 3600, raGameId: 1, raTotal: 68, raUnlocked: 68, raUnlockedHc: 68, raPoints: 645 }],
  ['snes', 'Super Metroid (Japan, USA) (En).sfc', 'Super Metroid', 1994, 'Nintendo R&D1', 'Nintendo', 'Action-Adventure', { lastPlayed: now - 2 * DAY, playtime: 6 * 3600, raGameId: 2, raTotal: 52, raUnlocked: 18, raUnlockedHc: 0 }],
  ['snes', 'Chrono Trigger (USA).sfc', 'Chrono Trigger', 1995, 'Square', 'Square', 'RPG', { favorite: true, raGameId: 319, raTotal: 77, raUnlocked: 0, raUnlockedHc: 0 }],
  ['snes', 'EarthBound (USA).sfc', 'EarthBound', 1994, 'Ape / HAL Laboratory', 'Nintendo', 'RPG', {}],
  ['snes', 'Super Mario Kart (USA).sfc', 'Super Mario Kart', 1992, 'Nintendo EAD', 'Nintendo', 'Racing', { lastPlayed: now - 30 * DAY, playtime: 3 * 3600 }],
  ['snes', 'F-Zero (USA).sfc', 'F-Zero', 1990, 'Nintendo EAD', 'Nintendo', 'Racing', {}],
  ['nes', 'Super Mario Bros. 3 (USA).nes', 'Super Mario Bros. 3', 1988, 'Nintendo EAD', 'Nintendo', 'Platformer', { lastPlayed: now - 15 * DAY, playtime: 2 * 3600 }],
  ['nes', 'Mega Man 2 (USA).nes', 'Mega Man 2', 1988, 'Capcom', 'Capcom', 'Action', { favorite: true }],
  ['nes', 'Metroid (USA).nes', 'Metroid', 1986, 'Nintendo R&D1', 'Nintendo', 'Action-Adventure', {}],
  ['nes', 'Castlevania (USA).nes', 'Castlevania', 1986, 'Konami', 'Konami', 'Action', {}],
  ['nes', "Kirby's Adventure (USA).nes", "Kirby's Adventure", 1993, 'HAL Laboratory', 'Nintendo', 'Platformer', {}],
  ['gb', "Legend of Zelda, The - Link's Awakening (USA, Europe).gb", "The Legend of Zelda - Link's Awakening", 1993, 'Nintendo EAD', 'Nintendo', 'Action-Adventure', { lastPlayed: now - 1 * DAY, playtime: 5 * 3600, raGameId: 1995, raTotal: 40, raUnlocked: 22, raUnlockedHc: 0 }],
  ['gb', 'Tetris (World) (Rev 1).gb', 'Tetris', 1989, 'Nintendo R&D1', 'Nintendo', 'Puzzle', {}],
  ['gb', 'Pokemon - Red Version (USA, Europe) (SGB Enhanced).gb', 'Pokemon - Red Version', 1996, 'Game Freak', 'Nintendo', 'RPG', {}],
  ['gbc', 'Pokemon - Crystal Version (USA, Europe).gbc', 'Pokemon - Crystal Version', 2000, 'Game Freak', 'Nintendo', 'RPG', { favorite: true }],
  ['gbc', 'Wario Land 3 (World) (En,Ja).gbc', 'Wario Land 3', 2000, 'Nintendo R&D1', 'Nintendo', 'Platformer', {}],
  ['gba', 'Metroid Fusion (USA).gba', 'Metroid Fusion', 2002, 'Nintendo R&D1', 'Nintendo', 'Action-Adventure', { lastPlayed: now - 4 * DAY, playtime: 4 * 3600 }],
  ['gba', 'Advance Wars (USA).gba', 'Advance Wars', 2001, 'Intelligent Systems', 'Nintendo', 'Strategy', {}],
  ['gba', 'Golden Sun (USA, Europe).gba', 'Golden Sun', 2001, 'Camelot', 'Nintendo', 'RPG', {}],
  ['gba', 'Pokemon - Emerald Version (USA, Europe).gba', 'Pokemon - Emerald Version', 2004, 'Game Freak', 'Nintendo', 'RPG', {}],
  ['n64', 'Super Mario 64 (USA).z64', 'Super Mario 64', 1996, 'Nintendo EAD', 'Nintendo', 'Platformer', { lastPlayed: now - 6 * DAY, playtime: 9 * 3600 }],
  ['n64', 'Legend of Zelda, The - Ocarina of Time (USA).z64', 'The Legend of Zelda - Ocarina of Time', 1998, 'Nintendo EAD', 'Nintendo', 'Action-Adventure', { favorite: true }],
  ['n64', 'Mario Kart 64 (USA).z64', 'Mario Kart 64', 1996, 'Nintendo EAD', 'Nintendo', 'Racing', {}],
  ['n64', 'Banjo-Kazooie (USA).z64', 'Banjo-Kazooie', 1998, 'Rare', 'Nintendo', 'Platformer', {}],
  ['nds', 'Mario Kart DS (USA, Australia).nds', 'Mario Kart DS', 2005, 'Nintendo EAD', 'Nintendo', 'Racing', {}],
  ['3ds', 'Fire Emblem - Awakening (USA).3ds', 'Fire Emblem - Awakening', 2013, 'Intelligent Systems', 'Nintendo', 'Strategy RPG', { favorite: true }],
  ['3ds', 'Super Mario 3D Land (USA).3ds', 'Super Mario 3D Land', 2011, 'Nintendo EAD Tokyo', 'Nintendo', 'Platformer', {}],
  ['md', 'Sonic The Hedgehog 2 (World).md', 'Sonic The Hedgehog 2', 1992, 'Sonic Team', 'Sega', 'Platformer', { lastPlayed: now - 12 * DAY, playtime: 1 * 3600 }],
  ['md', 'Streets of Rage 2 (USA).md', 'Streets of Rage 2', 1992, 'Sega / Ancient', 'Sega', "Beat 'em up", { favorite: true }],
  ['md', 'Gunstar Heroes (USA).md', 'Gunstar Heroes', 1993, 'Treasure', 'Sega', 'Run and gun', {}],
  ['md', 'Phantasy Star IV (USA).md', 'Phantasy Star IV', 1993, 'Sega', 'Sega', 'RPG', {}],
  ['sms', 'Alex Kidd in Miracle World (USA, Europe).sms', 'Alex Kidd in Miracle World', 1986, 'Sega', 'Sega', 'Platformer', {}],
  ['gg', 'Sonic The Hedgehog (Japan, USA).gg', 'Sonic The Hedgehog', 1991, 'Ancient', 'Sega', 'Platformer', {}],
  ['dc', 'Jet Grind Radio (USA).gdi', 'Jet Grind Radio', 2000, 'Smilebit', 'Sega', 'Action', { lastPlayed: now - 20 * DAY, playtime: 2 * 3600 }],
  ['dc', 'Crazy Taxi (USA).gdi', 'Crazy Taxi', 2000, 'Hitmaker', 'Sega', 'Racing', {}],
  ['saturn', 'Nights into Dreams... (USA).cue', 'Nights into Dreams...', 1996, 'Sonic Team', 'Sega', 'Action', {}],
  ['psx', 'Castlevania - Symphony of the Night (USA).cue', 'Castlevania - Symphony of the Night', 1997, 'Konami', 'Konami', 'Action-Adventure', { favorite: true, lastPlayed: now - 3 * DAY, playtime: 11 * 3600 }],
  ['psx', 'Final Fantasy VII (USA).m3u', 'Final Fantasy VII', 1997, 'Square', 'Sony', 'RPG', {}],
  ['psx', 'Crash Bandicoot (USA).chd', 'Crash Bandicoot', 1996, 'Naughty Dog', 'Sony', 'Platformer', {}],
  ['psx', 'Spyro the Dragon (USA).chd', 'Spyro the Dragon', 1998, 'Insomniac Games', 'Sony', 'Platformer', {}],
  ['ps2', 'Shadow of the Colossus (USA).iso', 'Shadow of the Colossus', 2005, 'Team Ico', 'Sony', 'Action-Adventure', {}],
  ['ps2', 'Okami (USA).iso', 'Okami', 2006, 'Clover Studio', 'Capcom', 'Action-Adventure', {}],
  ['psp', 'Patapon (USA).iso', 'Patapon', 2007, 'Pyramid', 'Sony', 'Rhythm', {}],
  ['unknown', 'disc_backup_03.chd', 'disc backup 03', null, null, null, null, { needsReview: true }],
];

const COVER_BASE = 'https://raw.githubusercontent.com/libretro-thumbnails';
const noCover = new Set(['Super Metroid (Japan, USA) (En)', 'Pokemon - Crystal Version (USA, Europe)', 'Mario Kart DS (USA, Australia)', 'Nights into Dreams... (USA)', 'Okami (USA)', 'disc_backup_03']);

function coverFor(c: ConsoleDef | undefined, file: string): string | null {
  const stem = file.replace(/\.[^.]+$/, '');
  if (!c || noCover.has(stem)) return null;
  return `${COVER_BASE}/${encodeURIComponent(c.thumbSystem.replace(/ /g, '_'))}/master/Named_Boxarts/${encodeURIComponent(stem)}.png`;
}

const games: Game[] = seeds.map(([consoleId, file, title, year, developer, publisher, genre, extra], i) => {
  const c = consoles.find((x) => x.id === consoleId);
  const root = '/home/deck/Documents/retroGG/ROMs';
  return {
    id: i + 1,
    path: c ? `${root}/${c.family}/${c.short}/${file}` : `/run/media/deck/SD/roms/${file}`,
    innerName: null,
    fileName: file,
    consoleId,
    title,
    region: /\((USA[^)]*|World|Japan[^)]*|Europe)\)/.exec(file)?.[1] ?? null,
    year,
    developer,
    publisher,
    genre,
    description: null,
    coverPath: coverFor(c, file),
    size: [262144, 524288, 1048576, 4194304, 33554432, 734003200][i % 6],
    fingerprint: `crc:${(0x9a3f00 + i * 7919).toString(16).padStart(8, '0')}`,
    raHash: null,
    raGameId: null,
    raTotal: null,
    raUnlocked: null,
    raUnlockedHc: null,
    raPoints: null,
    raSyncedAt: null,
    favorite: false,
    completed: false,
    coreOverride: null,
    needsReview: false,
    missing: false,
    metadataState: 1,
    addedAt: now - (seeds.length - i) * 3 * DAY,
    lastPlayed: null,
    playCount: extra?.lastPlayed ? 3 : 0,
    playtime: 0,
    ...extra,
  };
});

const descriptions: Record<number, string> = {
  1: 'Mario and Luigi travel to Dinosaur Land, where Bowser has kidnapped Princess Toadstool. Ninety-six exits are hidden across its maps, and Yoshi joins the adventure for the first time.',
  2: 'Link crosses between the Light World and the Dark World to rescue the descendants of the seven sages and recover the Master Sword.',
  36: 'Alucard wakes to find Dracula’s castle risen again. The castle is an inverted labyrinth, and a second castle waits for anyone who looks closely.',
};
for (const [id, d] of Object.entries(descriptions)) games[+id - 1].description = d;

let settings: Settings = {
  theme: 'smoke', defaultView: 'grid', scanOnLaunch: true, importMode: 'copy', autoOrganize: true,
  scanDirs: ['/run/media/deck/SD/roms'], fetchCovers: true, coverKind: 'boxart', reduceMotion: false, sound: false,
  retroarch: { executable: null, coresDir: null, preferredCores: {}, manageSaveDirs: true, fullscreen: true },
  achievements: { username: 'deckplayer', hardcore: false, syncOnLaunch: true, shareWithRetroarch: true },
};

const installedCores = ['citra', 'snes9x', 'bsnes', 'mesen', 'gambatte', 'mgba', 'mupen64plus_next', 'genesis_plus_gx', 'swanstation', 'flycast', 'ppsspp', 'melondsds'];

const achievementNames: [string, string, number][] = [
  ['First steps', 'Clear the first level', 5], ['Secret exit', 'Find a hidden exit in the first world', 10],
  ['Cape feather', 'Collect the cape and fly over a whole stage', 10], ['Ghost house', 'Escape a ghost house', 5],
  ['Star road', 'Reach the Star Road', 25], ['Switch palace', 'Press every switch palace switch', 25],
  ['No damage', 'Clear a castle without taking a hit', 25], ['Special zone', 'Finish the special zone', 50],
];

function progressFor(g: Game): GameProgress | null {
  if (!g.raGameId || !g.raTotal) return null;
  const list = achievementNames.map(([title, description, points], i) => ({
    id: g.raGameId! * 100 + i, title, description, points, badgeUrl: '', badgeLockedUrl: '',
    earnedAt: i < Math.round((g.raUnlocked! / g.raTotal!) * achievementNames.length) ? new Date((now - i * DAY * 2) * 1000).toISOString().slice(0, 19).replace('T', ' ') : null,
    earnedHardcoreAt: null, displayOrder: i, kind: i === 7 ? 'win_condition' : null,
  }));
  return {
    gameId: g.raGameId, title: g.title, consoleName: null, iconUrl: null, boxArtUrl: null, developer: g.developer, publisher: g.publisher,
    genre: g.genre, released: String(g.year), total: g.raTotal, unlocked: g.raUnlocked ?? 0, unlockedHardcore: g.raUnlockedHc ?? 0,
    pointsTotal: list.reduce((a, b) => a + b.points, 0), pointsEarned: list.filter((a) => a.earnedAt).reduce((a, b) => a + b.points, 0),
    achievements: list, fetchedAt: now,
  };
}

const backups: Record<number, Backup[]> = {
  1: [{ id: '20261118-201544', path: '', created: now - 7 * DAY, files: 3, size: 6144, label: 'Manual backup' }],
};

const delay = <T>(v: T, ms = 120) => new Promise<T>((r) => setTimeout(() => r(structuredClone(v)), ms));
const listeners: Record<string, ((p: unknown) => void)[]> = {};
const emit = (e: string, p: unknown) => (listeners[e] || []).forEach((cb) => cb(p));

export function mockApi(): Api {
  const params = new URLSearchParams(location.search);
  const empty = params.has('empty');
  if (empty) games.length = 0;
  // ?big=3000 — a synthetic large library for performance checks.
  const big = Number(params.get('big') ?? 0);
  for (let i = 0; i < big; i++) {
    const c = consoles[i % consoles.length];
    games.push({ ...games[i % seeds.length], id: 10000 + i, consoleId: c.id, title: `Test Game ${String(i).padStart(4, '0')}`, fileName: `Test Game ${i}.rom`, coverPath: i % 4 ? null : games[i % seeds.length].coverPath, favorite: i % 17 === 0, lastPlayed: null });
  }
  const find = (id: number) => {
    const g = games.find((x) => x.id === id);
    if (!g) throw new Error('That game is no longer in your library.');
    return g;
  };
  return {
    bootstrap: () => delay<Boot>({
      version: '0.1.0',
      paths: { root: '/home/deck/Documents/retroGG', roms: '/home/deck/Documents/retroGG/ROMs', saves: '/home/deck/Documents/retroGG/Saves', states: '/home/deck/Documents/retroGG/States', covers: '/home/deck/Documents/retroGG/Covers', metadata: '/home/deck/Documents/retroGG/Metadata', backups: '/home/deck/Documents/retroGG/Backups' },
      firstRun: empty, recoveredImports: 0, settings, consoles,
      retroarch: params.has('nora')
        ? { found: false, install: null, checked: ['/var/lib/flatpak/app/org.libretro.RetroArch', '~/.local/share/Steam/steamapps/common/RetroArch/retroarch', '/usr/bin/retroarch'] }
        : { found: true, install: { kind: 'flatpak', executable: 'org.libretro.RetroArch', coresDir: '/home/deck/.var/app/org.libretro.RetroArch/config/retroarch/cores', configDir: '/home/deck/.var/app/org.libretro.RetroArch/config/retroarch', cores: installedCores }, checked: [] },
      achievements: { connected: true, username: 'deckplayer', keyStorage: 'keyring', retroarchLinked: true, hardcore: false, profile: null, error: null },
      platform: 'linux', notice: null, logDir: '/home/deck/.local/state/retroGG',
    }, 260),
    listGames: () => delay(games),
    gameDetail: (id) => {
      const g = find(id);
      const c = consoles.find((x) => x.id === g.consoleId);
      const avail = c ? c.cores.filter((x) => installedCores.includes(x)) : [];
      const stem = g.fileName.replace(/\.[^.]+$/, '');
      const played = !!g.lastPlayed;
      const d: GameDetail = {
        game: g,
        saves: played ? [
          { kind: 'save', name: `${stem}.srm`, path: '', size: 2048, modified: g.lastPlayed!, slot: null, thumbnail: null },
          { kind: 'state', name: `${stem}.state1`, path: '', size: 412000, modified: g.lastPlayed! - 3600, slot: 1, thumbnail: null },
          { kind: 'state', name: `${stem}.state.auto`, path: '', size: 410112, modified: g.lastPlayed!, slot: -1, thumbnail: null },
        ] : [],
        backups: backups[id] ?? [],
        core: c ? (g.coreOverride ?? avail[0] ?? null) : null,
        coreError: !c ? 'Choose this game’s console in Manage before playing.' : avail.length ? null : `No ${c.name} core is installed in RetroArch. Open RetroArch, go to Main Menu › Online Updater › Core Downloader, and install one of: ${c.cores.join(', ')}.`,
        coresAvailable: avail,
        bios: c?.bios ?? null,
        fileExists: !g.missing,
        achievements: progressFor(g),
      };
      return delay(d, 90);
    },
    setFlag: (id, flag, value) => { const g = find(id); g[flag] = value; return delay(g, 40); },
    updateGame: (id, patch) => {
      const g = find(id);
      Object.assign(g, patch);
      if (patch.consoleId) g.needsReview = false;
      return delay(g, 60);
    },
    removeFromLibrary: (id) => { games.splice(games.findIndex((g) => g.id === id), 1); return delay(undefined); },
    async importPaths(paths) {
      const total = 6;
      for (let i = 0; i <= total; i++) {
        emit('import-progress', { done: i, total, current: paths[0]?.split('/').pop() ?? `rom_${i}.sfc` });
        await new Promise((r) => setTimeout(r, 220));
      }
      return { added: [], duplicates: [{ path: paths[0] ?? '', gameId: 1, title: 'Super Mario World', consoleId: 'snes', note: 'Same ROM as Super Mario World (USA).sfc' }], unidentified: [], errors: [], alreadyInLibrary: 5, scanned: total } as ImportReport;
    },
    async scanLibrary() {
      return this.importPaths(['/home/deck/Documents/retroGG/ROMs']);
    },
    organizePlan: () => delay([{ gameId: 3, title: 'Super Metroid', from: '/home/deck/Documents/retroGG/ROMs/Super Metroid (Japan, USA) (En).sfc', to: '/home/deck/Documents/retroGG/ROMs/Nintendo/SNES/Super Metroid (Japan, USA) (En).sfc' }]),
    organizeApply: (ids) => delay(ids.length, 400),
    refreshMetadata: (id) => delay(id ? 1 : games.length),
    detectRetroarch: async () => (await this_boot()).retroarch,
    async launchGame(id) {
      const g = find(id);
      const c = consoles.find((x) => x.id === g.consoleId);
      const core = c?.cores.find((x) => installedCores.includes(x));
      if (!core) throw new Error(`No ${c?.name ?? 'matching'} core is installed in RetroArch. Open RetroArch, go to Main Menu › Online Updater › Core Downloader, and install one of: ${c?.cores.join(', ')}.`);
      g.lastPlayed = now; g.playCount++;
      setTimeout(() => emit('game-started', { gameId: id, core, adoptedSaves: 0 }), 50);
      if (!params.has('stay')) setTimeout(() => emit('game-exited', { gameId: id, seconds: 2520, code: 0, error: null }), 6000);
      return { gameId: id, core, adoptedSaves: 0 };
    },
    backupSaves: (id) => {
      const b: Backup = { id: new Date().toISOString().replace(/[-:T]/g, '').slice(0, 15), path: '', created: Math.floor(Date.now() / 1000), files: 3, size: 824160, label: 'Manual backup' };
      (backups[id] ??= []).unshift(b);
      return delay(b, 300);
    },
    restoreBackup: () => delay({ id: 'before', path: '', created: now, files: 3, size: 824160, label: 'Before restore' }, 300),
    raStatus: () => delay({ connected: true, username: 'deckplayer', keyStorage: 'keyring' as const, retroarchLinked: true, hardcore: settings.achievements.hardcore, profile: { user: 'deckplayer', totalPoints: 4210, totalTruePoints: 9875, userPic: null, richPresence: null }, error: null }),
    raConnect: (username) => delay({ connected: true, username, keyStorage: 'keyring' as const, retroarchLinked: true, hardcore: false, profile: null, error: null }, 500),
    raDisconnect: () => delay({ connected: false, username: null, keyStorage: null, retroarchLinked: false, hardcore: false, profile: null, error: null }),
    raGame: (id) => delay(progressFor(find(id)), 300),
    raRecent: () => delay([]),
    raSync: () => delay(4, 600),
    saveSettings: (s) => { settings = structuredClone(s); return delay(settings); },
    storageUsage: () => delay({ roms: 18.4e9, saves: 3.1e6, states: 212e6, covers: 41e6, backups: 9.8e6, externalRoms: 6.2e9 }, 300),
    reveal: () => delay(undefined),
    pickFiles: () => delay(['/home/deck/Downloads/Super Mario World (USA).sfc']),
    pickFolder: () => delay('/home/deck/Downloads/roms'),
    pickFile: () => delay('/opt/retroarch/retroarch'),
    coverSrc: (p) => p,
    on: async (event, cb) => {
      (listeners[event] ??= []).push(cb as (p: unknown) => void);
      return () => { listeners[event] = listeners[event].filter((x) => x !== cb); };
    },
    onDrop: async () => () => {},
  };
  async function this_boot() {
    return (await mockApi().bootstrap());
  }
}
