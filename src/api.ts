// One API surface for the UI. Inside the app it calls the Rust commands; in a plain browser
// (design work, screenshots) it falls back to a demo library so every screen can be seen.

import type {
  Boot, Game, GameDetail, GameProgress, ImportMode, ImportReport, PlannedMove,
  RaStatus, RecentUnlock, RetroArchStatus, Settings, Usage, Backup,
} from './types';

export const isTauri = '__TAURI_INTERNALS__' in window;

type Unlisten = () => void;

export interface Api {
  bootstrap(): Promise<Boot>;
  listGames(): Promise<Game[]>;
  gameDetail(id: number): Promise<GameDetail>;
  setFlag(id: number, flag: 'favorite' | 'completed', value: boolean): Promise<Game>;
  updateGame(id: number, patch: Record<string, unknown>): Promise<Game>;
  removeFromLibrary(id: number): Promise<void>;
  importPaths(paths: string[], mode?: ImportMode): Promise<ImportReport>;
  scanLibrary(): Promise<ImportReport>;
  organizePlan(): Promise<PlannedMove[]>;
  organizeApply(ids: number[]): Promise<number>;
  refreshMetadata(id?: number): Promise<number>;
  detectRetroarch(): Promise<RetroArchStatus>;
  launchGame(id: number): Promise<{ gameId: number; core: string; adoptedSaves: number }>;
  backupSaves(id: number): Promise<Backup | null>;
  restoreBackup(id: number, backupId: string): Promise<Backup | null>;
  raStatus(online: boolean): Promise<RaStatus>;
  raConnect(username: string, apiKey: string, password?: string): Promise<RaStatus>;
  raDisconnect(): Promise<RaStatus>;
  raGame(id: number): Promise<GameProgress | null>;
  raRecent(): Promise<RecentUnlock[]>;
  raSync(): Promise<number>;
  saveSettings(s: Settings): Promise<Settings>;
  storageUsage(): Promise<Usage>;
  reveal(path: string): Promise<void>;
  pickFiles(): Promise<string[]>;
  pickFolder(): Promise<string | null>;
  pickFile(): Promise<string | null>;
  coverSrc(path: string | null): string | null;
  on<T>(event: string, cb: (payload: T) => void): Promise<Unlisten>;
  onDrop(cb: (paths: string[] | null, hovering: boolean) => void): Promise<Unlisten>;
}

async function tauriApi(): Promise<Api> {
  const { invoke, convertFileSrc } = await import('@tauri-apps/api/core');
  const { listen } = await import('@tauri-apps/api/event');
  const { getCurrentWebview } = await import('@tauri-apps/api/webview');
  const dialog = await import('@tauri-apps/plugin-dialog');
  const romFilters = [
    {
      name: 'Games',
      extensions: ['nes', 'fds', 'sfc', 'smc', 'gb', 'gbc', 'gba', 'n64', 'z64', 'v64', 'nds', '3ds', 'cci', 'cxi', '3dsx', 'sms', 'md', 'gen', 'smd', 'gg',
        'bin', 'cue', 'chd', 'iso', 'cso', 'pbp', 'm3u', 'gdi', 'cdi', 'img', 'ccd', 'pce', 'a26', 'lnx', 'ngp', 'ngc', 'ws',
        'wsc', 'vb', '32x', 'zip', '7z'],
    },
  ];
  return {
    bootstrap: () => invoke('bootstrap'),
    listGames: () => invoke('list_games'),
    gameDetail: (id) => invoke('game_detail', { id }),
    setFlag: (id, flag, value) => invoke('set_flag', { id, flag, value }),
    updateGame: (id, patch) => invoke('update_game', { id, patch }),
    removeFromLibrary: (id) => invoke('remove_from_library', { id }),
    importPaths: (paths, mode) => invoke('import_paths', { paths, mode }),
    scanLibrary: () => invoke('scan_library'),
    organizePlan: () => invoke('organize_plan'),
    organizeApply: (ids) => invoke('organize_apply', { ids }),
    refreshMetadata: (id) => invoke('refresh_metadata', { id: id ?? null }),
    detectRetroarch: () => invoke('detect_retroarch'),
    launchGame: (id) => invoke('launch_game', { id }),
    backupSaves: (id) => invoke('backup_saves', { id }),
    restoreBackup: (id, backupId) => invoke('restore_backup', { id, backupId }),
    raStatus: (online) => invoke('ra_status', { online }),
    raConnect: (username, apiKey, password) => invoke('ra_connect', { username, apiKey, password: password || null }),
    raDisconnect: () => invoke('ra_disconnect'),
    raGame: (id) => invoke('ra_game', { id }),
    raRecent: () => invoke('ra_recent'),
    raSync: () => invoke('ra_sync'),
    saveSettings: (settings) => invoke('save_settings', { settings }),
    storageUsage: () => invoke('storage_usage'),
    reveal: (path) => invoke('reveal', { path }),
    async pickFiles() {
      const r = await dialog.open({ multiple: true, directory: false, filters: romFilters, title: 'Add games' });
      return r ? (Array.isArray(r) ? r : [r]) : [];
    },
    async pickFolder() {
      const r = await dialog.open({ multiple: false, directory: true, title: 'Choose a folder' });
      return typeof r === 'string' ? r : null;
    },
    async pickFile() {
      const r = await dialog.open({ multiple: false, directory: false, title: 'Choose the RetroArch program' });
      return typeof r === 'string' ? r : null;
    },
    coverSrc: (p) => (p ? convertFileSrc(p) : null),
    on: (event, cb) => listen(event, (e) => cb(e.payload as never)),
    async onDrop(cb) {
      return getCurrentWebview().onDragDropEvent((e) => {
        const p = e.payload;
        if (p.type === 'over' || p.type === 'enter') cb(null, true);
        else if (p.type === 'drop') cb(p.paths, false);
        else cb(null, false);
      });
    },
  };
}

let api: Api;

export async function initApi(): Promise<Api> {
  if (api) return api;
  api = isTauri ? await tauriApi() : (await import('./mock')).mockApi();
  return api;
}

export function getApi(): Api {
  return api;
}
