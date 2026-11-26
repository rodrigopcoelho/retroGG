// Adding games: pick files or folders (or drop them on the window), watch them get identified
// and filed, then see exactly what happened: added, duplicates, unknown, problems.

import gsap from 'gsap';
import { getApi } from './api';
import { confirmDialog, cycleValue, errorText, openSheet, reduced, setRow, toast, toggle, type Sheet } from './components';
import { h, fill, svg } from './dom';
import { focus } from './nav';
import { navigate, reload } from './router';
import { store, changed } from './store';
import type { ImportMode, ImportProgress, ImportReport } from './types';

let active: Sheet | null = null;

export function openImport(o: { scan?: boolean; paths?: string[] }) {
  if (active) return;
  const api = getApi();
  const sheet = openSheet({ title: 'Add games', sub: 'ROMs you own, from anywhere on this device.', onClose: () => { active = null; } });
  active = sheet;

  const options = () => {
    const s = store.settings;
    const modeRow = setRow({
      label: 'When adding files',
      desc: s.importMode === 'copy' ? 'A copy goes into retroGG. The originals stay where they are.' : 'Files move into retroGG after each copy is checked.',
      value: cycleValue(s.importMode === 'copy' ? 'Copy' : 'Move'),
      onPress: async () => { s.importMode = s.importMode === 'copy' ? 'move' : 'copy'; await save(); options(); focus(sheet.body.querySelector('#imp-mode')!); },
      id: 'imp-mode',
    });
    const orgRow = setRow({
      label: 'Sort into console folders',
      desc: `Files go to ROMs/Nintendo/SNES, ROMs/Sony/PlayStation and so on.`,
      value: toggle(s.autoOrganize),
      onPress: async () => { s.autoOrganize = !s.autoOrganize; await save(); options(); focus(sheet.body.querySelector('#imp-org')!); },
      id: 'imp-org',
    });
    orgRow.setAttribute('aria-pressed', String(s.autoOrganize));
    fill(sheet.body, 
      setRow({ label: 'Choose files', desc: 'Pick one or many ROMs, disc images or zip archives.', value: svg('file'), onPress: async () => { const p = await api.pickFiles(); if (p.length) run(sheet, p); } }),
      setRow({ label: 'Choose a folder', desc: 'Everything inside is checked, including subfolders.', value: svg('folder'), onPress: async () => { const p = await api.pickFolder(); if (p) run(sheet, [p]); } }),
      setRow({ label: 'Scan the ROMs folder', desc: h('span', null, 'Finds new files in ', h('span', { class: 'mono' }, store.boot.paths.roms), store.settings.scanDirs.length ? ` and ${store.settings.scanDirs.length} other folder${store.settings.scanDirs.length > 1 ? 's' : ''}` : '', '. Nothing is moved.'), value: svg('scan'), onPress: () => run(sheet, null) }),
      h('div', { style: 'height:18px' }),
      modeRow,
      orgRow,
      store.boot.platform !== 'linux' || matchMedia('(pointer: fine)').matches ? h('p', { class: 'muted', style: 'font-size:13.5px;padding:18px 0 0' }, 'You can also drop files or folders anywhere on this window.') : null,
    );
    fill(sheet.foot, h('button', { class: 'btn btn--ghost slot', 'data-nav': true, onclick: sheet.close }, 'Close'));
  };
  options();
  if (o.scan) run(sheet, null);
  else if (o.paths?.length) run(sheet, o.paths);
}

async function save() {
  try { store.settings = await getApi().saveSettings(store.settings); } catch (e) { toast(errorText(e), 'error'); }
}

async function run(sheet: Sheet, paths: string[] | null) {
  const mode: ImportMode = store.settings.importMode;
  if (paths && mode === 'move') {
    const ok = await confirmDialog({
      title: 'Move these files into retroGG?',
      body: `${paths.length === 1 ? 'The selected item' : `${paths.length} items`} will be moved into ${store.boot.paths.roms}. Each original is removed only after its copy is checked.`,
      confirm: 'Move files',
    });
    if (!ok) return;
  }
  return run2(sheet, paths, paths ? mode : 'inPlace');
}

async function run2(sheet: Sheet, paths: string[] | null, mode: ImportMode) {
  const api = getApi();
  const bar = h('i');
  const status = h('p', { class: 'muted', style: 'font-size:14px;min-height:1.5em;overflow-wrap:anywhere' }, 'Looking for games…');
  const count = h('p', { class: 'num', style: 'font:800 34px/1 var(--f-display);letter-spacing:-.04em' }, '0');
  fill(sheet.body, 
    h('div', { style: 'display:grid;gap:14px;padding-top:12px', 'aria-live': 'polite' },
      h('p', { class: 'h2' }, paths ? (mode === 'move' ? 'Moving games in' : 'Copying games in') : 'Scanning your folders'),
      count,
      h('div', { class: 'progress' }, bar),
      status,
    ),
  );
  fill(sheet.foot, h('p', { class: 'muted', style: 'font-size:13.5px;margin-right:auto' }, 'You can keep this open; files are never overwritten.'));
  const off = await api.on<ImportProgress>('import-progress', (p) => {
    bar.style.width = `${p.total ? (p.done / p.total) * 100 : 0}%`;
    count.textContent = `${p.done} / ${p.total}`;
    status.textContent = p.current || 'Finishing up…';
  });
  let report: ImportReport;
  try {
    report = paths ? await api.importPaths(paths, mode) : await api.scanLibrary();
  } catch (e) {
    off();
    fill(sheet.body, h('div', { class: 'notice' }, svg('alert'), h('div', null, h('b', null, 'The import stopped.'), h('br'), errorText(e))));
    fill(sheet.foot, h('button', { class: 'btn slot', 'data-nav': true, 'data-autofocus': true, onclick: sheet.close }, 'Close'));
    return;
  }
  off();
  store.games = await api.listGames();
  changed();
  reload();
  showReport(sheet, report);
}

function showReport(sheet: Sheet, r: ImportReport) {
  const added = r.added.length - r.unidentified.length;
  const num = (n: number, label: string) => h('div', { class: 'report__num' }, h('b', { class: 'num' }, String(n)), h('span', null, label));
  const list = (title: string, items: ImportReport['added'], max = 6) => items.length
    ? h('div', { class: 'report__list' }, h('p', { class: 'h2', style: 'margin:14px 0 4px' }, title),
        items.slice(0, max).map((i) => h('p', null, h('b', null, i.title), i.note ? ` · ${i.note}` : '')),
        items.length > max ? h('p', null, `and ${items.length - max} more`) : null)
    : null;
  const done = h('button', { class: 'btn btn--on slot', 'data-nav': true, 'data-autofocus': true, onclick: sheet.close }, 'Done');
  fill(sheet.body, 
    h('div', { class: 'report' },
      h('p', { class: 'h2', style: 'padding-top:12px' }, r.scanned ? `Checked ${r.scanned} ${r.scanned === 1 ? 'file' : 'files'}` : 'No game files found'),
      h('div', { class: 'report__nums' }, num(added, 'added'), num(r.duplicates.length, 'duplicates'), num(r.unidentified.length, 'need a console'), num(r.errors.length, 'problems')),
      r.alreadyInLibrary ? h('p', { class: 'muted', style: 'font-size:14px' }, `${r.alreadyInLibrary} ${r.alreadyInLibrary === 1 ? 'was' : 'were'} already in your library.`) : null,
      r.scanned === 0 ? h('p', { class: 'muted', style: 'font-size:14px' }, 'retroGG looks for ROMs, disc images (cue, chd, iso, gdi, pbp, m3u) and zip archives. Other files are ignored.') : null,
      list('Need a console', r.unidentified),
      list('Skipped duplicates', r.duplicates),
      list('Problems', r.errors),
      added ? h('p', { class: 'muted', style: 'font-size:14px;margin-top:10px' }, store.settings.fetchCovers ? 'Box art and details are being fetched in the background.' : 'Box art download is off in Settings › Library.') : null,
    ),
  );
  fill(sheet.foot, 
    r.unidentified.length ? h('button', { class: 'btn slot', 'data-nav': true, onclick: () => { sheet.close(); navigate({ name: 'library', params: { console: 'unknown' } }); } }, 'Sort unknown files') : null,
    done,
  );
  focus(done, { instant: true });
}

/** Drag and drop onto the window. */
export async function installDrop() {
  let overlay: HTMLElement | null = null;
  await getApi().onDrop((paths, hovering) => {
    if (hovering && !overlay) {
      overlay = h('div', { class: 'drop', 'aria-hidden': 'true' }, h('b', null, 'Drop to add'), h('span', null, `They’ll be ${store.settings.importMode === 'move' ? 'moved' : 'copied'} into retroGG and sorted by console.`));
      document.getElementById('layer')!.append(overlay);
      if (!reduced()) gsap.from(overlay, { opacity: 0, scale: 0.98, duration: 0.25 });
    }
    if (!hovering && overlay) {
      overlay.remove();
      overlay = null;
    }
    if (paths?.length) {
      if (active) toast('Finish the current import first.');
      else openImport({ paths });
    }
  });
}
