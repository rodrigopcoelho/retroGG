// A game's page: the cover seated over its lit slot, PLAY, and everything retroGG knows about
// it: details, achievements, saves and backups, and the file itself.

import { getApi } from '../api';
import { card, confirmDialog, cover, errorText, mediaColor, row, titleNodes, toast } from '../components';
import { h, svg, fmtAgo, fmtBytes, fmtDate, fmtDuration } from '../dom';
import { focus, focused } from '../nav';
import { reload, type Route, type View } from '../router';
import { store, consoleOf, upsertGame, changed } from '../store';
import type { Game, GameDetail, GameProgress } from '../types';
import { playGame } from '../play';
import { openManage } from '../manage';

/** Toggle favorite and update every card for this game in place (focus stays put). */
export async function toggleFavorite(g: Game) {
  try {
    const next = await getApi().setFlag(g.id, 'favorite', !g.favorite);
    upsertGame(next);
    replaceCards(next);
    toast(next.favorite ? `Added ${next.title} to favorites` : `Removed ${next.title} from favorites`, 'info', 2200);
    changed();
  } catch (e) {
    toast(errorText(e), 'error');
  }
}

export function replaceCards(g: Game) {
  const open = (x: Game, from: HTMLElement) => import('../router').then((r) => r.navigate({ name: 'game', params: { id: x.id } }, { from }));
  document.querySelectorAll<HTMLElement>(`#main [data-game="${g.id}"]`).forEach((old) => {
    const fresh = old.classList.contains('row') ? row(g, open) : old.classList.contains('card') ? card(g, open) : null;
    if (!fresh) return;
    const wasFocused = old.classList.contains('is-focus');
    old.replaceWith(fresh);
    if (wasFocused) focus(fresh, { scroll: false });
  });
}

export async function renderGame(route: Route): Promise<View> {
  const id = Number(route.params?.id);
  const api = getApi();
  const d: GameDetail = await api.gameDetail(id);
  const g = d.game;
  upsertGame(g);
  const c = consoleOf(g);
  const color = mediaColor(g);

  const art = h('div', { class: 'game__art', style: `--media:${color}` }, cover(g, { big: true, eager: true }));
  const playBtn = h('button', { class: 'play', 'data-nav': true, 'data-key': 'play', disabled: !!d.coreError || !d.fileExists, onclick: () => playGame(g, art) },
    h('span', { class: 'play__led' }), 'Play');
  const favBtn = h('button', { class: `btn slot${g.favorite ? ' btn--on' : ''}`, 'data-nav': true, 'data-key': 'fav', 'aria-pressed': String(g.favorite), onclick: () => toggleFavorite(g).then(() => reload()) },
    svg(g.favorite ? 'starFill' : 'star'), g.favorite ? 'Favorite' : 'Add to favorites');
  const manageBtn = h('button', { class: 'btn slot', 'data-nav': true, 'data-key': 'manage', onclick: () => openManage(d) }, svg('sliders'), 'Manage');

  const notices: HTMLElement[] = [];
  if (!d.fileExists) notices.push(notice('The game file is missing.', `retroGG last saw it at:\n${g.path}\nIf it’s on an SD card, insert the card and rescan from Settings › Library.`));
  else if (d.coreError) notices.push(notice(g.needsReview ? 'Which console is this for?' : 'Can’t play this yet.', d.coreError));
  else if (d.bios) notices.push(notice('Before you play', d.bios));

  const meta = [
    g.year ? h('span', null, h('b', null, String(g.year))) : null,
    g.developer ? h('span', null, g.developer) : null,
    g.publisher && g.publisher !== g.developer ? h('span', null, g.publisher) : null,
    g.genre ? h('span', null, g.genre) : null,
    g.region ? h('span', null, g.region) : null,
  ].filter(Boolean);

  const achBlock = h('section', { class: 'block', 'aria-label': 'Achievements' });
  const drawAch = (p: GameProgress | null, loading = false) => achBlock.replaceChildren(...achievements(g, p, loading));
  drawAch(d.achievements, store.ra.connected && !d.achievements && !!c?.raId);

  const el = h('article', { class: 'game', style: `--media:${color}` },
    h('aside', { class: 'game__side' },
      art,
      h('div', { class: 'game__slot', 'aria-hidden': 'true' }),
      h('dl', { class: 'facts' },
        h('dt', null, 'Last played'), h('dd', null, fmtAgo(g.lastPlayed)),
        h('dt', null, 'Time played'), h('dd', { class: 'num' }, g.playtime ? fmtDuration(g.playtime) : 'None yet'),
        h('dt', null, 'Sessions'), h('dd', { class: 'num' }, String(g.playCount)),
        h('dt', null, 'Core'), h('dd', null, d.core ?? 'None'),
      ),
    ),
    h('div', null,
      h('header', { 'data-top': true },
        h('p', { class: 'game__sys' }, h('i', { class: 'sw' }), c?.name ?? 'Unsorted'),
        h('h1', { class: 'game__title' }, titleNodes(g.title)),
        meta.length ? h('p', { class: 'game__meta' }, meta) : null,
        h('div', { class: 'game__actions', 'data-row': true }, playBtn, favBtn, manageBtn),
        notices,
      ),
      g.description ? h('section', { class: 'block' },
        h('div', { class: 'sec-head' }, h('h2', { class: 'h2' }, 'About'), h('span', { class: 'rule' })),
        h('p', { class: 'about' }, g.description)) : null,
      achBlock,
      savesBlock(d),
      fileBlock(d),
    ),
  );

  if (store.ra.connected && c?.raId) {
    api.raGame(id).then((p) => { if (el.isConnected) drawAch(p); }).catch(() => { if (el.isConnected) drawAch(d.achievements); });
  }

  return {
    el,
    title: g.title,
    ctx: `${c?.short ?? 'Unsorted'} · ${g.fileName}`,
    hints: [{ b: 'y', label: 'Favorite' }, { b: 'start', label: 'Manage' }],
    hero: () => art,
    initialFocus: () => (playBtn.disabled ? manageBtn : playBtn),
    onButton: (b) => {
      if (b === 'y') { favBtn.click(); return true; }
      if (b === 'start') { openManage(d); return true; }
      return false;
    },
  };
}

function notice(title: string, text: string) {
  return h('div', { class: 'notice', role: 'note' }, svg('alert'), h('div', null, h('b', null, title), h('br'), text));
}

function achievements(g: Game, p: GameProgress | null, loading: boolean): Node[] {
  const head = h('div', { class: 'sec-head' }, h('h2', { class: 'h2' }, 'Achievements'), h('span', { class: 'rule' }),
    p ? h('span', { class: 'muted', style: 'font-size:14px' }, `Synced ${fmtAgo(p.fetchedAt).toLowerCase()}`) : null);
  if (!store.ra.connected) {
    return [head, h('p', { class: 'ach-note' }, 'Connect RetroAchievements in Settings to see achievements for this game.')];
  }
  if (!p) {
    return [head, h('p', { class: 'ach-note' }, loading ? 'Checking RetroAchievements…' : 'RetroAchievements has no achievements for this version of the game.')];
  }
  const pct = p.total ? Math.round((p.unlocked / p.total) * 100) : 0;
  const hc = store.ra.hardcore || p.unlockedHardcore > 0;
  return [
    head,
    h('div', { class: 'ach-head' },
      h('p', { class: 'ach-pct num' }, String(pct), h('small', null, '%')),
      h('div', { class: 'ach-bar', role: 'progressbar', 'aria-valuenow': pct, 'aria-valuemin': 0, 'aria-valuemax': 100, 'aria-label': 'Achievement progress' }, h('i', { style: `width:${pct}%` })),
      h('p', { class: 'ach-nums' },
        h('b', { class: 'num' }, `${p.unlocked} of ${p.total}`), ' unlocked', h('br'),
        h('span', { class: 'num' }, `${p.pointsEarned} / ${p.pointsTotal} points`),
        hc ? [h('br'), `${p.unlockedHardcore} in hardcore`] : null),
    ),
    h('div', { class: 'ach-list' }, [...p.achievements].sort((a, b) => Number(!!b.earnedAt) - Number(!!a.earnedAt) || a.displayOrder - b.displayOrder).map((a) => {
      const earned = !!a.earnedAt;
      const badge = a.badgeUrl
        ? h('img', { src: earned ? a.badgeUrl : a.badgeLockedUrl, alt: '', loading: 'lazy', width: 52, height: 52 })
        : h('span', { class: 'num' }, String(a.points));
      return h('div', { class: `ach slot ${earned ? 'is-earned' : 'is-locked'}`, 'data-nav': true, tabindex: 0, style: `--media:${mediaColor(g)}`, 'aria-label': `${a.title}. ${a.description}. ${a.points} points. ${earned ? 'Unlocked' : 'Locked'}` },
        h('span', { class: 'ach__badge' }, badge),
        h('span', null, h('span', { class: 'ach__title', style: 'display:block' }, a.title), h('span', { class: 'ach__desc' }, a.description)),
        h('span', { class: 'ach__pts' }, earned ? `+${a.points}` : `${a.points}`),
      );
    })),
  ];
}

function savesBlock(d: GameDetail): HTMLElement {
  const api = getApi();
  const g = d.game;
  const label = (s: GameDetail['saves'][0]) => s.kind === 'save' ? 'Save' : s.slot === -1 ? 'Auto state' : `State ${s.slot ?? 0}`;
  const backup = h('button', { class: 'btn btn--small slot', 'data-nav': true, disabled: !d.saves.length, onclick: async () => {
    try {
      const b = await api.backupSaves(g.id);
      toast(b ? `Backed up ${b.files} files` : 'Nothing to back up yet');
      reload();
    } catch (e) { toast(errorText(e), 'error'); }
  } }, svg('save'), 'Back up now');

  return h('section', { class: 'block', 'aria-label': 'Saves' },
    h('div', { class: 'sec-head' }, h('h2', { class: 'h2' }, 'Saves & states'), h('span', { class: 'rule' })),
    d.saves.length
      ? h('div', { class: 'files' }, d.saves.map((s) => h('div', { class: 'file' },
          h('span', { class: 'file__kind' }, label(s)),
          h('span', { class: 'file__name' }, s.name),
          h('span', { class: 'mono' }, fmtBytes(s.size)),
          h('span', { class: 'mono' }, fmtDate(s.modified)),
        )))
      : h('p', { class: 'ach-note' }, 'No saves yet. When you save in-game or make a save state, it’s kept in retroGG’s Saves and States folders.'),
    d.backups.length ? h('div', { class: 'files', style: 'margin-top:22px' },
      d.backups.map((b) => h('div', { class: 'file', style: 'grid-template-columns: 74px minmax(0,1fr) 90px auto' },
        h('span', { class: 'file__kind' }, 'Backup'),
        h('span', { class: 'file__name' }, `${b.label} · ${b.files} files`),
        h('span', { class: 'mono' }, fmtBytes(b.size)),
        h('button', { class: 'btn btn--small btn--ghost slot', 'data-nav': true, 'data-key': `restore-${b.id}`, onclick: async () => {
          const ok = await confirmDialog({
            title: 'Restore this backup?',
            body: `Your current saves for ${g.title} are backed up first, then replaced with the backup from ${fmtDate(b.created)}.`,
            confirm: 'Restore backup',
          });
          if (!ok) return;
          try {
            await api.restoreBackup(g.id, b.id);
            toast('Backup restored. Your previous saves are kept as “Before restore”.');
            reload();
          } catch (e) { toast(errorText(e), 'error'); }
        } }, svg('restore'), fmtDate(b.created)),
      ))) : null,
    h('div', { class: 'file-actions', 'data-row': true },
      backup,
      h('button', { class: 'btn btn--small btn--ghost slot', 'data-nav': true, onclick: () => api.reveal(`${store.boot.paths.saves}/${consoleOf(g)?.short ?? ''}`).catch((e) => toast(errorText(e), 'error')) }, svg('folder'), 'Open saves folder'),
    ),
  );
}

function fileBlock(d: GameDetail): HTMLElement {
  const g = d.game;
  return h('section', { class: 'block', 'aria-label': 'File' },
    h('div', { class: 'sec-head' }, h('h2', { class: 'h2' }, 'File'), h('span', { class: 'rule' })),
    h('dl', { class: 'facts', style: 'grid-template-columns: 140px 1fr; font-size: 14px' },
      h('dt', null, 'Location'), h('dd', { class: 'mono', style: 'text-align:left;overflow-wrap:anywhere' }, g.path),
      g.innerName ? [h('dt', null, 'Inside archive'), h('dd', { class: 'mono', style: 'text-align:left' }, g.innerName)] : null,
      h('dt', null, 'Size'), h('dd', { class: 'mono', style: 'text-align:left' }, fmtBytes(g.size)),
      h('dt', null, 'Fingerprint'), h('dd', { class: 'mono', style: 'text-align:left' }, g.fingerprint),
      g.raHash ? [h('dt', null, 'RA hash'), h('dd', { class: 'mono', style: 'text-align:left' }, g.raHash)] : null,
      h('dt', null, 'Added'), h('dd', { style: 'text-align:left' }, fmtDate(g.addedAt)),
    ),
    h('div', { class: 'file-actions', 'data-row': true },
      h('button', { class: 'btn btn--small btn--ghost slot', 'data-nav': true, onclick: () => getApi().reveal(g.path).catch((e) => toast(errorText(e), 'error')) }, svg('folder'), 'Show in folder'),
    ),
  );
}

export function currentGameId(): number | null {
  const el = focused()?.closest<HTMLElement>('[data-game]');
  return el ? Number(el.dataset.game) : null;
}
