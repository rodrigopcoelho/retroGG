// Shapes returned by the Rust commands (serde camelCase).

export interface ConsoleDef {
  id: string;
  name: string;
  short: string;
  family: 'Nintendo' | 'Sega' | 'Sony' | 'Other';
  folder: string;
  extensions: string[];
  sharedExtensions: string[];
  cores: string[];
  raId: number | null;
  thumbSystem: string;
  color: string;
  year: number;
  bios: string | null;
  raHashable: boolean;
}

export interface Game {
  id: number;
  path: string;
  innerName: string | null;
  fileName: string;
  consoleId: string;
  title: string;
  region: string | null;
  year: number | null;
  developer: string | null;
  publisher: string | null;
  genre: string | null;
  description: string | null;
  coverPath: string | null;
  size: number;
  fingerprint: string;
  raHash: string | null;
  raGameId: number | null;
  raTotal: number | null;
  raUnlocked: number | null;
  raUnlockedHc: number | null;
  raPoints: number | null;
  raSyncedAt: number | null;
  favorite: boolean;
  completed: boolean;
  coreOverride: string | null;
  needsReview: boolean;
  missing: boolean;
  metadataState: number;
  addedAt: number;
  lastPlayed: number | null;
  playCount: number;
  playtime: number;
}

export interface Paths {
  root: string;
  roms: string;
  saves: string;
  states: string;
  covers: string;
  metadata: string;
  backups: string;
}

export interface Settings {
  theme: 'smoke' | 'oled' | 'label';
  defaultView: 'grid' | 'list';
  scanOnLaunch: boolean;
  importMode: 'copy' | 'move';
  autoOrganize: boolean;
  scanDirs: string[];
  fetchCovers: boolean;
  coverKind: 'boxart' | 'title' | 'snap';
  reduceMotion: boolean;
  sound: boolean;
  retroarch: {
    executable: string | null;
    coresDir: string | null;
    preferredCores: Record<string, string>;
    manageSaveDirs: boolean;
    fullscreen: boolean;
  };
  achievements: {
    username: string | null;
    hardcore: boolean;
    syncOnLaunch: boolean;
    shareWithRetroarch: boolean;
  };
}

export interface RetroArchInstall {
  kind: 'flatpak' | 'steam' | 'appImage' | 'native' | 'macApp' | 'custom';
  executable: string;
  coresDir: string | null;
  configDir: string | null;
  cores: string[];
}

export interface RetroArchStatus {
  found: boolean;
  install: RetroArchInstall | null;
  checked: string[];
}

export interface RaProfile {
  user: string;
  totalPoints: number;
  totalTruePoints: number;
  userPic: string | null;
  richPresence: string | null;
}

export interface RaStatus {
  connected: boolean;
  username: string | null;
  keyStorage: 'keyring' | 'userFile' | null;
  retroarchLinked: boolean;
  hardcore: boolean;
  profile: RaProfile | null;
  error: string | null;
}

export interface Achievement {
  id: number;
  title: string;
  description: string;
  points: number;
  badgeUrl: string;
  badgeLockedUrl: string;
  earnedAt: string | null;
  earnedHardcoreAt: string | null;
  displayOrder: number;
  kind: string | null;
}

export interface GameProgress {
  gameId: number;
  title: string;
  consoleName: string | null;
  iconUrl: string | null;
  boxArtUrl: string | null;
  developer: string | null;
  publisher: string | null;
  genre: string | null;
  released: string | null;
  total: number;
  unlocked: number;
  unlockedHardcore: number;
  pointsTotal: number;
  pointsEarned: number;
  achievements: Achievement[];
  fetchedAt: number;
}

export interface RecentUnlock {
  gameId: number;
  gameTitle: string;
  title: string;
  description: string;
  points: number;
  badgeUrl: string;
  date: string;
  hardcore: boolean;
}

export interface SaveFile {
  kind: 'save' | 'state';
  name: string;
  path: string;
  size: number;
  modified: number;
  slot: number | null;
  thumbnail: string | null;
}

export interface Backup {
  id: string;
  path: string;
  created: number;
  files: number;
  size: number;
  label: string;
}

export interface GameDetail {
  game: Game;
  saves: SaveFile[];
  backups: Backup[];
  core: string | null;
  coreError: string | null;
  coresAvailable: string[];
  bios: string | null;
  fileExists: boolean;
  achievements: GameProgress | null;
}

export interface Boot {
  version: string;
  paths: Paths;
  firstRun: boolean;
  recoveredImports: number;
  settings: Settings;
  consoles: ConsoleDef[];
  retroarch: RetroArchStatus;
  achievements: RaStatus;
  platform: string;
  notice: string | null;
  logDir: string;
}

export interface ReportItem {
  path: string;
  gameId: number | null;
  title: string;
  consoleId: string | null;
  note: string | null;
}

export interface ImportReport {
  added: ReportItem[];
  duplicates: ReportItem[];
  unidentified: ReportItem[];
  errors: ReportItem[];
  alreadyInLibrary: number;
  scanned: number;
}

export interface ImportProgress {
  done: number;
  total: number;
  current: string;
}

export interface PlannedMove {
  gameId: number;
  title: string;
  from: string;
  to: string;
}

export interface Usage {
  roms: number;
  saves: number;
  states: number;
  covers: number;
  backups: number;
  externalRoms: number;
}

export type ImportMode = 'inPlace' | 'copy' | 'move';
