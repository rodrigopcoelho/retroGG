// Settings: every row is one press of A. Cyclers step through options, toggles flip.

import { getApi } from '../api';
import { confirmDialog, cycleValue, errorText, openSheet, setRow, toast, toggle } from '../components';
import { h, fill, svg, fmtBytes } from '../dom';
import { focus, focused } from '../nav';
import { navigate, reload, type Route, type View } from '../router';
import { store, changed } from '../store';
import { applyTheme, refreshRail } from '../shell';
import type { Settings, Usage } from '../types';
import { openImport } from '../importer';

const SECTIONS = [
  ['general', 'General'], ['retroarch', 'RetroArch'], ['achievements', 'RetroAchievements'],
  ['library', 'Library'], ['storage', 'Storage'], ['about', 'About'],
] as const;
type Section = (typeof SECTIONS)[number][0];

const THEMES: [Settings['theme'], string][] = [['smoke', 'Smoke'], ['oled', 'OLED black'], ['label', 'Label (light)']];
const COVERS: [Settings['coverKind'], string][] = [['boxart', 'Box art'], ['title', 'Title screen'], ['snap', 'Gameplay']];

async function save(msg?: string) {
  try {
    store.settings = await getApi().saveSettings(store.settings);
    applyTheme();
    if (msg) toast(msg, 'info', 2200);
  } catch (e) {
    toast(errorText(e), 'error');
  }
}

export function renderSettings(route: Route): View {
  const section = (route.params?.section as Section) ?? 'general';
  const body = h('div');
  const el = h('section', null,
    h('header', { class: 'page-head', 'data-top': true }, h('h1', { class: 'page-title' }, 'Settings')),
    h('div', { class: 'settings' },
      h('nav', { class: 'subnav', 'aria-label': 'Settings sections' }, SECTIONS.map(([id, label]) =>
        h('button', { class: 'rail__item slot', 'data-nav': true, 'data-key': `s-${id}`, 'aria-current': id === section ? 'page' : undefined, onclick: () => navigate({ name: 'settings', params: { section: id } }) },
          h('span', null, label)))),
      body,
    ),
  );

  const redraw = async () => {
    const keep = (focused()?.closest('[id]') as HTMLElement | null)?.id;
    body.replaceChildren(...(await SECTION_RENDER[section](redraw)));
    if (keep) {
      const k = body.querySelector<HTMLElement>(`#${keep}`);
      if (k) focus(k, { scroll: false });
    }
  };
  redraw();

  return {
    el,
    title: 'Settings',
    ctx: `retroGG ${store.boot.version}`,
    initialFocus: () => el.querySelector<HTMLElement>(`[data-key="s-${section}"]`),
    hints: [{ b: 'lb', label: 'Sections' }],
  };
}

type Redraw = () => void;
const sec = (title: string, ...rows: (Node | null)[]) => h('section', { class: 'set-sec' }, h('h2', { class: 'h2' }, title), ...rows);

function toggleRow(o: { id: string; label: string; desc: string; get: () => boolean; set: (v: boolean) => void; redraw: Redraw }) {
  const r = setRow({ id: o.id, label: o.label, desc: o.desc, value: toggle(o.get()), onPress: async () => { o.set(!o.get()); await save(); o.redraw(); } });
  r.setAttribute('aria-pressed', String(o.get()));
  return r;
}

function cycleRow<T extends string>(o: { id: string; label: string; desc: string; options: [T, string][]; get: () => T; set: (v: T) => void; redraw: Redraw }) {
  const cur = o.options.find((x) => x[0] === o.get()) ?? o.options[0];
  return setRow({
    id: o.id, label: o.label, desc: o.desc, value: cycleValue(cur[1]),
    onPress: async () => { const i = o.options.indexOf(cur); o.set(o.options[(i + 1) % o.options.length][0]); await save(); o.redraw(); },
  });
}

const SECTION_RENDER: Record<Section, (redraw: Redraw) => Promise<Node[]> | Node[]> = {
  general: (redraw) => {
    const s = store.settings;
    return [sec('General',
      cycleRow({ id: 'g-theme', label: 'Theme', desc: 'Smoke is the default. OLED black turns the background fully off on OLED screens.', options: THEMES, get: () => s.theme, set: (v) => { s.theme = v; }, redraw }),
      cycleRow({ id: 'g-view', label: 'Library view', desc: 'How the library opens. Press Select in the library to switch.', options: [['grid', 'Grid'], ['list', 'List']], get: () => s.defaultView, set: (v) => { s.defaultView = v; }, redraw }),
      toggleRow({ id: 'g-scan', label: 'Look for new games on start', desc: 'Scans your ROM folders each time retroGG opens. Nothing is moved.', get: () => s.scanOnLaunch, set: (v) => { s.scanOnLaunch = v; }, redraw }),
      toggleRow({ id: 'g-motion', label: 'Reduce motion', desc: 'Turns off movement and transitions. Follows your system setting too.', get: () => s.reduceMotion, set: (v) => { s.reduceMotion = v; }, redraw }),
    )];
  },

  retroarch: async (redraw) => {
    const api = getApi();
    const s = store.settings;
    const ra = store.retroarch;
    const kinds: Record<string, string> = { flatpak: 'Flatpak (Discover)', steam: 'Steam', appImage: 'AppImage', native: 'System package', macApp: 'App', custom: 'Custom path' };
    const consolesWithGames = [...store.consoles.values()].filter((c) => store.games.some((g) => g.consoleId === c.id));
    return [
      sec('RetroArch',
        setRow({
          id: 'ra-detect', label: ra.found ? `Found: ${kinds[ra.install!.kind] ?? ra.install!.kind}` : 'RetroArch not found',
          desc: ra.found ? h('span', null, h('span', { class: 'mono' }, ra.install!.executable), ` · ${ra.install!.cores.length} cores`) : 'Install it from Discover in Desktop Mode, or from Steam. Then press A to look again.',
          value: h('span', { class: 'cycle' }, 'Detect again'),
          onPress: async () => {
            store.retroarch = await api.detectRetroarch();
            refreshRail();
            toast(store.retroarch.found ? `Found RetroArch with ${store.retroarch.install!.cores.length} cores` : 'Still not found', store.retroarch.found ? 'info' : 'error');
            redraw();
          },
        }),
        setRow({
          id: 'ra-exe', label: 'RetroArch program', desc: s.retroarch.executable ? h('span', { class: 'mono' }, s.retroarch.executable) : 'Automatic. Choose a file only if RetroArch is somewhere unusual.',
          value: h('span', { class: 'cycle' }, s.retroarch.executable ? 'Use automatic' : 'Choose…'),
          onPress: async () => {
            if (s.retroarch.executable) s.retroarch.executable = null;
            else { const p = await api.pickFile(); if (!p) return; s.retroarch.executable = p; }
            await save(); store.retroarch = await api.detectRetroarch(); refreshRail(); redraw();
          },
        }),
        setRow({
          id: 'ra-cores', label: 'Cores folder', desc: h('span', { class: 'mono' }, s.retroarch.coresDir ?? ra.install?.coresDir ?? 'Not found'),
          value: h('span', { class: 'cycle' }, s.retroarch.coresDir ? 'Use automatic' : 'Choose…'),
          onPress: async () => {
            if (s.retroarch.coresDir) s.retroarch.coresDir = null;
            else { const p = await api.pickFolder(); if (!p) return; s.retroarch.coresDir = p; }
            await save(); store.retroarch = await api.detectRetroarch(); redraw();
          },
        }),
        toggleRow({ id: 'ra-saves', label: 'Keep saves in retroGG', desc: `RetroArch saves to ${store.boot.paths.saves} and ${store.boot.paths.states}, sorted by console. Existing RetroArch saves are copied in the first time you play.`, get: () => s.retroarch.manageSaveDirs, set: (v) => { s.retroarch.manageSaveDirs = v; }, redraw }),
        toggleRow({ id: 'ra-full', label: 'Start games full screen', desc: 'Recommended on Steam Deck.', get: () => s.retroarch.fullscreen, set: (v) => { s.retroarch.fullscreen = v; }, redraw }),
      ),
      ra.found ? sec('Core for each console',
        h('p', { class: 'muted', style: 'font-size:14px;margin:4px 0 6px' }, 'Only consoles in your library are listed. Automatic picks the first installed core from retroGG’s recommended order.'),
        ...consolesWithGames.map((c) => {
          const installed = c.cores.filter((x) => ra.install!.cores.includes(x));
          const options: [string, string][] = [['', `Automatic${installed[0] ? ` (${installed[0]})` : ''}`], ...installed.map((x): [string, string] => [x, x])];
          if (!installed.length) return setRow({ label: c.name, desc: `No core installed. Get one of ${c.cores.join(', ')} from RetroArch’s Core Downloader.`, value: h('span', { class: 'muted' }, 'Missing') });
          return cycleRow({
            id: `core-${c.id}`, label: c.name, desc: c.bios ?? `${installed.length} of ${c.cores.length} recommended cores installed`,
            options, get: () => s.retroarch.preferredCores[c.id] ?? '',
            set: (v) => { if (v) s.retroarch.preferredCores[c.id] = v; else delete s.retroarch.preferredCores[c.id]; }, redraw,
          });
        }),
      ) : sec('Getting RetroArch',
        h('ol', { class: 'steps', style: 'margin-top:10px' },
          h('li', { class: 'step' }, h('span', { class: 'step__n' }, '1'), h('b', null, 'Switch to Desktop Mode'), h('p', null, 'Press the STEAM button, then Power › Switch to Desktop.')),
          h('li', { class: 'step' }, h('span', { class: 'step__n' }, '2'), h('b', null, 'Install RetroArch from Discover'), h('p', null, 'Search for RetroArch and install it. The Steam version works too.')),
          h('li', { class: 'step' }, h('span', { class: 'step__n' }, '3'), h('b', null, 'Download cores'), h('p', null, 'Open RetroArch › Online Updater › Core Downloader and install a core for each console you play.')),
        ),
        h('p', { class: 'muted', style: 'font-size:14px;margin-top:12px' }, `Checked: ${ra.checked.slice(0, 4).join(', ')}${ra.checked.length > 4 ? '…' : ''}`),
      ),
    ];
  },

  achievements: async (redraw) => {
    const api = getApi();
    const s = store.settings;
    const ra = store.ra;
    if (!ra.connected) {
      return [sec('RetroAchievements',
        h('p', { class: 'muted', style: 'font-size:15px;margin:6px 0 10px;max-width:60ch' }, 'Connect your account to see achievements for your games and unlock them while playing in RetroArch. retroGG uses the official RetroAchievements web API.'),
        setRow({ id: 'ach-connect', label: 'Connect account', desc: 'You’ll need your username and the web API key from retroachievements.org › Settings.', value: svg('link'), onPress: () => connectSheet(redraw) }),
      )];
    }
    const status = await api.raStatus(true).catch(() => ra);
    store.ra = { ...status, connected: true };
    const where = status.keyStorage === 'keyring' ? 'Your API key is in the system keyring.' : 'No system keyring was available, so your API key is in a file only your user can read.';
    return [
      sec('RetroAchievements',
        setRow({
          label: `Connected as ${status.profile?.user ?? ra.username}`,
          desc: status.error ? status.error : status.profile ? `${status.profile.totalPoints.toLocaleString()} points · ${where}` : where,
          value: h('span', { class: `status`, style: 'padding:0;width:auto' }, h('i', { class: `dot ${status.error ? 'warn' : 'on'}` })),
        }),
        setRow({
          id: 'ach-sync', label: 'Sync now', desc: 'Updates achievement progress for every game in your library.',
          onPress: async () => {
            try { const n = await api.raSync(); store.games = await api.listGames(); changed(); toast(`Updated ${n} ${n === 1 ? 'game' : 'games'}`); } catch (e) { toast(errorText(e), 'error'); }
          },
        }),
        toggleRow({ id: 'ach-hc', label: 'Hardcore mode', desc: 'Achievements count double, but save states, rewind and cheats are off in RetroArch. Applies to the next game you start.', get: () => s.achievements.hardcore, set: (v) => { s.achievements.hardcore = v; }, redraw }),
        toggleRow({ id: 'ach-share', label: 'Sign RetroArch in for me', desc: status.retroarchLinked ? 'RetroArch uses your account while playing, so achievements unlock as you earn them.' : 'Reconnect with your password once to let RetroArch unlock achievements.', get: () => s.achievements.shareWithRetroarch, set: (v) => { s.achievements.shareWithRetroarch = v; }, redraw }),
        toggleRow({ id: 'ach-auto', label: 'Sync after playing', desc: 'Refreshes a game’s achievements when you quit it.', get: () => s.achievements.syncOnLaunch, set: (v) => { s.achievements.syncOnLaunch = v; }, redraw }),
        setRow({
          id: 'ach-off', label: 'Disconnect', desc: 'Removes your API key and RetroArch token from this device.',
          onPress: async () => {
            const ok = await confirmDialog({ title: 'Disconnect RetroAchievements?', body: 'Your achievements stay on retroachievements.org. retroGG forgets your key and token.', confirm: 'Disconnect', danger: true });
            if (!ok) return;
            store.ra = await api.raDisconnect();
            refreshRail();
            redraw();
          },
        }),
      ),
    ];
  },

  library: (redraw) => {
    const api = getApi();
    const s = store.settings;
    return [
      sec('Folders',
        setRow({ label: 'ROMs folder', desc: h('span', { class: 'mono' }, store.boot.paths.roms), value: svg('folder'), onPress: () => api.reveal(store.boot.paths.roms) }),
        ...s.scanDirs.map((d, i) => setRow({
          id: `dir-${i}`, label: 'Also scanned', desc: h('span', { class: 'mono' }, d), value: h('span', { class: 'cycle' }, 'Remove'),
          onPress: async () => { s.scanDirs.splice(i, 1); await save('Folder removed. Its games stay until you rescan.'); redraw(); },
        })),
        setRow({
          id: 'dir-add', label: 'Add a folder to scan', desc: 'Games there stay where they are, for example a roms folder on your SD card.', value: svg('plus'),
          onPress: async () => { const p = await api.pickFolder(); if (!p || s.scanDirs.includes(p)) return; s.scanDirs.push(p); await save(); redraw(); },
        }),
        setRow({ id: 'scan', label: 'Scan for new games', desc: 'Checks every folder above.', value: svg('scan'), onPress: () => openImport({ scan: true }) }),
      ),
      sec('Organizing',
        cycleRow({ id: 'l-mode', label: 'Adding files', desc: 'Copy keeps your originals. Move removes each original after its copy is checked.', options: [['copy', 'Copy'], ['move', 'Move']], get: () => s.importMode, set: (v) => { s.importMode = v; }, redraw }),
        toggleRow({ id: 'l-org', label: 'Sort new games into console folders', desc: 'Added games go to ROMs/<Maker>/<Console>.', get: () => s.autoOrganize, set: (v) => { s.autoOrganize = v; }, redraw }),
        setRow({ id: 'l-tidy', label: 'Tidy the ROMs folder', desc: 'Finds games in ROMs that aren’t in their console folder and shows you the moves first.', onPress: tidy }),
      ),
      sec('Artwork and details',
        toggleRow({ id: 'l-covers', label: 'Download box art', desc: 'From the libretro thumbnails project. Needs an internet connection.', get: () => s.fetchCovers, set: (v) => { s.fetchCovers = v; }, redraw }),
        cycleRow({ id: 'l-kind', label: 'Cover style', desc: 'Used for games without art yet.', options: COVERS, get: () => s.coverKind, set: (v) => { s.coverKind = v; }, redraw }),
        setRow({ id: 'l-refetch', label: 'Look for missing art and details', desc: 'Runs in the background. Your own edits are never replaced.', onPress: async () => { const n = await api.refreshMetadata(); toast(`Checking ${n} games in the background`); } }),
      ),
    ];
  },

  storage: async () => {
    const u: Usage = await getApi().storageUsage();
    const parts: [string, number, string][] = [['ROMs in retroGG', u.roms, 'var(--ink)'], ['Save states', u.states, '#8a7fd1'], ['Saves', u.saves, '#55a36b'], ['Covers', u.covers, '#d9a43b'], ['Backups', u.backups, '#4a90e2']];
    const total = parts.reduce((a, p) => a + p[1], 0) || 1;
    const p = store.boot.paths;
    return [
      sec('Storage',
        h('div', { class: 'usage' },
          h('p', null, h('b', { class: 'num', style: 'font:800 30px/1 var(--f-display);letter-spacing:-.04em' }, fmtBytes(total)), h('span', { class: 'muted' }, ' in ', h('span', { class: 'mono' }, p.root))),
          h('div', { class: 'usage__bar', role: 'img', 'aria-label': parts.map((x) => `${x[0]} ${fmtBytes(x[1])}`).join(', ') }, parts.map(([, n, c]) => h('i', { style: `width:${(n / total) * 100}%;background:${c}` }))),
          h('div', { class: 'usage__legend' }, parts.map(([l, n, c]) => h('span', null, h('i', { class: 'sw', style: `background:${c}` }), `${l} `, h('b', { class: 'num' }, fmtBytes(n))))),
          u.externalRoms ? h('p', { class: 'muted', style: 'font-size:14px' }, `Plus ${fmtBytes(u.externalRoms)} of games scanned in other folders.`) : null,
        ),
        setRow({ label: 'Saves', desc: h('span', { class: 'mono' }, p.saves), value: svg('folder'), onPress: () => getApi().reveal(p.saves) }),
        setRow({ label: 'Save states', desc: h('span', { class: 'mono' }, p.states), value: svg('folder'), onPress: () => getApi().reveal(p.states) }),
        setRow({ label: 'Backups', desc: h('span', { class: 'mono' }, p.backups), value: svg('folder'), onPress: () => getApi().reveal(p.backups) }),
      ),
    ];
  },

  about: () => [
    sec('About retroGG',
      setRow({ label: 'Version', value: h('span', { class: 'mono' }, store.boot.version) }),
      setRow({ label: 'Library', desc: `${store.games.length} games across ${new Set(store.games.map((g) => g.consoleId)).size} consoles` }),
      setRow({ label: 'Controls', desc: 'D-pad or left stick moves, A selects, B goes back, Y adds a favorite, X searches, L1 and R1 switch sections, Menu opens Manage on a game page. On a keyboard: arrows, Enter, Esc, F, /, Q and E.' }),
      setRow({ label: 'Artwork', desc: 'Box art comes from the libretro-thumbnails project. Achievements come from RetroAchievements.org. Games run in RetroArch.' }),
    ),
  ],
};

function connectSheet(redraw: Redraw) {
  const api = getApi();
  const sheet = openSheet({ title: 'Connect RetroAchievements', sub: 'Your password is used once to sign RetroArch in and is never saved.' });
  const input = (label: string, name: string, type = 'text', hint?: string) =>
    h('label', { class: 'input' }, h('span', null, label), h('input', { name, type, autocomplete: 'off', spellcheck: 'false', 'data-nav': true }), hint ? h('small', null, hint) : null);
  const form = h('form', { class: 'form', onsubmit: (e: Event) => e.preventDefault() },
    input('Username', 'user'),
    input('Web API key', 'key', 'password', 'Find it at retroachievements.org › Settings › Keys. It lets retroGG read your progress.'),
    input('Password (optional)', 'pass', 'password', 'Only needed so RetroArch can unlock achievements while you play. retroGG swaps it for a sign-in token and forgets it.'),
    h('p', { class: 'muted', style: 'font-size:13px' }, 'On Steam Deck, press STEAM + X to open the keyboard.'),
  );
  fill(sheet.body, form);
  const go = h('button', { class: 'btn btn--on slot', 'data-nav': true, onclick: async () => {
    const v = (k: string) => (form.elements.namedItem(k) as HTMLInputElement).value;
    go.disabled = true;
    go.textContent = 'Connecting…';
    try {
      store.ra = await api.raConnect(v('user'), v('key'), v('pass') || undefined);
      store.settings.achievements.username = store.ra.username;
      (form.elements.namedItem('pass') as HTMLInputElement).value = '';
      sheet.close();
      refreshRail();
      toast(`Connected as ${store.ra.username}. Matching your games in the background.`);
      redraw();
    } catch (e) {
      toast(errorText(e), 'error');
      go.disabled = false;
      go.textContent = 'Connect';
    }
  } }, 'Connect');
  fill(sheet.foot, h('button', { class: 'btn btn--ghost slot', 'data-nav': true, onclick: sheet.close }, 'Cancel'), go);
}

async function tidy() {
  const api = getApi();
  const plan = await api.organizePlan();
  if (!plan.length) {
    toast('Everything in ROMs is already in its console folder.');
    return;
  }
  const ok = await confirmDialog({
    title: `Move ${plan.length} ${plan.length === 1 ? 'game' : 'games'}?`,
    body: h('div', null,
      'These files are in ROMs but not in their console’s folder. Saves keep working because file names don’t change.',
      h('ul', { class: 'moves' }, plan.slice(0, 30).map((m) => h('li', null, h('b', null, m.title), m.to.replace(store.boot.paths.roms, 'ROMs')))),
    ),
    confirm: 'Move them',
  });
  if (!ok) return;
  try {
    const n = await api.organizeApply(plan.map((m) => m.gameId));
    store.games = await api.listGames();
    changed();
    toast(`Moved ${n} ${n === 1 ? 'game' : 'games'}`);
    reload();
  } catch (e) {
    toast(errorText(e), 'error');
  }
}
