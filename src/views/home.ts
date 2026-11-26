// Home: the game you were last playing, seated in front of a slow-drifting backdrop of its
// own art, then shelves. On an empty library it becomes the first-run checklist.

import gsap from 'gsap';
import { getApi } from '../api';
import { card, cover, mediaColor, reduced, titleNodes } from '../components';
import { h, svg, fmtAgo, fmtDuration } from '../dom';
import { focused } from '../nav';
import { navigate, type View } from '../router';
import { store, consoleOf, byTitle, FAMILIES, FAMILY_LABEL } from '../store';
import type { Game } from '../types';
import { playGame } from '../play';
import { openImport } from '../importer';
import { toggleFavorite } from './game';

const openGame = (g: Game, from: HTMLElement) => navigate({ name: 'game', params: { id: g.id } }, { from });

function shelf(title: string, games: Game[], more?: () => void, key?: string): HTMLElement | null {
  if (!games.length) return null;
  return h('section', { class: 'shelf', 'aria-label': title },
    h('div', { class: 'sec-head' },
      h('h2', { class: 'h2' }, title),
      h('span', { class: 'rule' }),
      more ? h('button', { class: 'more slot', 'data-nav': true, 'data-key': `more-${key}`, onclick: more }, 'See all', svg('arrow')) : null,
    ),
    h('div', { class: 'shelf__row', 'data-row': true }, games.map((g) => card(g, openGame))),
  );
}

export function renderHome(): View {
  const games = store.games;
  if (!games.length) return onboarding();

  const played = games.filter((g) => g.lastPlayed).sort((a, b) => b.lastPlayed! - a.lastPlayed!);
  const added = [...games].sort((a, b) => b.addedAt - a.addedAt);
  const hero = played[0] ?? games.find((g) => g.favorite) ?? added[0];
  const c = consoleOf(hero);

  const bg = h('div', { class: 'hero__bg', 'aria-hidden': 'true' });
  const setBg = (g: Game) => {
    const src = getApi().coverSrc(g.coverPath);
    bg.style.backgroundImage = src ? `url("${src}")` : 'none';
    bg.style.backgroundColor = src ? '' : mediaColor(g);
  };
  setBg(hero);

  const heroArt = h('div', { class: 'hero__art', style: `--media:${mediaColor(hero)}` }, cover(hero, { big: true, eager: true }));
  const playBtn = h('button', { class: 'play', 'data-nav': true, 'data-key': 'hero-play', onclick: () => playGame(hero, heroArt) },
    h('span', { class: 'play__led' }), hero.lastPlayed ? 'Continue' : 'Play');
  const kicker = hero.lastPlayed
    ? `Last played ${fmtAgo(hero.lastPlayed).toLowerCase()}`
    : hero.favorite ? 'From your favorites' : 'Newest on your shelf';
  const ra = store.ra.connected && hero.raTotal ? `${hero.raUnlocked ?? 0} of ${hero.raTotal} achievements` : null;

  const heroEl = h('section', { class: 'hero', 'data-top': true, style: `--media:${mediaColor(hero)}`, 'aria-label': 'Continue playing' },
    bg,
    heroArt,
    h('div', null,
      h('p', { class: 'hero__kicker' }, h('i', { class: 'sw' }), `${c?.short ?? 'Unsorted'} · ${kicker}`),
      h('h1', { class: 'hero__title' }, titleNodes(hero.title)),
      h('p', { class: 'hero__meta' },
        hero.year ? h('span', null, String(hero.year)) : null,
        hero.developer ? h('span', null, hero.developer) : null,
        hero.playtime ? h('span', null, `${fmtDuration(hero.playtime)} played`) : null,
        ra ? h('span', null, ra) : null,
      ),
      h('div', { class: 'hero__actions', 'data-row': true },
        playBtn,
        h('button', { class: 'btn slot', 'data-nav': true, onclick: () => navigate({ name: 'game', params: { id: hero.id } }, { from: heroArt }) }, 'Game details'),
      ),
    ),
  );

  const counts = new Map<string, number>();
  games.forEach((g) => counts.set(g.consoleId, (counts.get(g.consoleId) ?? 0) + 1));
  const consolesWithGames = [...store.consoles.values()].filter((c) => counts.has(c.id))
    .sort((a, b) => FAMILIES.indexOf(a.family) - FAMILIES.indexOf(b.family) || a.year - b.year);

  const favorites = games.filter((g) => g.favorite).sort(byTitle);
  const el = h('div', { class: 'home' },
    heroEl,
    shelf('Jump back in', played.filter((g) => g !== hero).slice(0, 14), () => navigate({ name: 'recent' }), 'recent'),
    shelf('Favorites', favorites.slice(0, 14), () => navigate({ name: 'favorites' }), 'fav'),
    shelf('Recently added', added.filter((g) => g !== hero).slice(0, 14), () => navigate({ name: 'library', params: { sort: 'added' } }), 'added'),
    h('section', { class: 'shelf', 'aria-label': 'Your consoles' },
      h('div', { class: 'sec-head' }, h('h2', { class: 'h2' }, 'Your consoles'), h('span', { class: 'rule' }),
        h('button', { class: 'more slot', 'data-nav': true, 'data-key': 'more-consoles', onclick: () => navigate({ name: 'consoles' }) }, 'All consoles', svg('arrow'))),
      h('div', { class: 'consoles-strip' }, consolesWithGames.map((c) =>
        h('button', { class: 'cart slot', 'data-nav': true, 'data-key': `c-${c.id}`, style: `--media:${c.color}`, onclick: () => navigate({ name: 'library', params: { console: c.id } }) },
          h('span', { class: 'cart__name' }, c.short),
          h('span', { class: 'cart__info' }, `${FAMILY_LABEL[c.family]} · ${c.year}`),
          h('span', { class: 'cart__count num' }, String(counts.get(c.id)), h('small', null, counts.get(c.id) === 1 ? 'game' : 'games')),
        ))),
    ),
  );

  // Idle: the backdrop drifts slowly; focusing another game crossfades it to that game's art.
  const drift = reduced() ? null : gsap.to(bg, { x: 34, y: -22, scale: 1.24, duration: 16, ease: 'sine.inOut', yoyo: true, repeat: -1 });
  let bgTimer = 0;
  let shown = hero.id;
  const onFocus = () => {
    clearTimeout(bgTimer);
    bgTimer = window.setTimeout(() => {
      const f = focused()?.closest<HTMLElement>('[data-game]');
      const id = f ? Number(f.dataset.game) : hero.id;
      if (id === shown) return;
      shown = id;
      const g = store.games.find((x) => x.id === id);
      if (!g) return;
      if (reduced()) return setBg(g);
      gsap.to(bg, { opacity: 0, duration: 0.25, onComplete: () => { setBg(g); gsap.to(bg, { opacity: 0.58, duration: 0.6 }); } });
    }, 260);
  };
  el.addEventListener('focusin', onFocus);

  const total = games.reduce((a, g) => a + g.playtime, 0);
  return {
    el,
    title: 'Home',
    ctx: `${games.length} ${games.length === 1 ? 'game' : 'games'} · ${fmtDuration(total)} played`,
    hints: [{ b: 'y', label: 'Favorite' }, { b: 'x', label: 'Search' }],
    initialFocus: () => playBtn,
    hero: () => null,
    onButton: (b) => {
      if (b === 'y') {
        const id = focused()?.closest<HTMLElement>('[data-game]')?.dataset.game;
        const g = id ? store.games.find((x) => x.id === Number(id)) : null;
        if (g) { toggleFavorite(g); return true; }
      }
      if (b === 'x') { navigate({ name: 'library', params: { search: 1 } }); return true; }
      return false;
    },
    destroy: () => { drift?.kill(); clearTimeout(bgTimer); },
  };
}

function onboarding(): View {
  const p = store.boot.paths;
  const ra = store.retroarch;
  const scan = h('button', { class: 'play', 'data-nav': true, onclick: () => openImport({ scan: true }) }, h('span', { class: 'play__led' }), 'Scan my ROMs folder');
  const el = h('div', { class: 'onboard', 'data-top': true },
    h('div', null,
      h('h1', { class: 'onboard__title' }, 'Your shelf is empty.'),
      h('p', { class: 'onboard__lead' }, 'Put your ROMs in the folder on the right, or add them from anywhere. retroGG works out the console, finds the box art and files each game where it belongs.'),
      h('div', { class: 'onboard__actions', 'data-row': true },
        scan,
        h('button', { class: 'btn slot', 'data-nav': true, onclick: () => openImport({}) }, svg('plus'), 'Add games'),
      ),
    ),
    h('ol', { class: 'steps' },
      h('li', { class: 'step' }, h('span', { class: 'step__n ok', 'aria-hidden': 'true' }, '1'), h('b', null, 'Your retroGG folder is ready'),
        h('p', null, 'ROMs, saves, states, covers and backups live in ', h('span', { class: 'mono' }, p.root), '. Console folders are already inside ROMs.')),
      h('li', { class: 'step' }, h('span', { class: `step__n ${ra.found ? 'ok' : 'warn'}`, 'aria-hidden': 'true' }, '2'),
        h('b', null, ra.found ? `RetroArch found (${ra.install!.kind === 'flatpak' ? 'Flatpak' : ra.install!.kind})` : 'RetroArch isn’t installed yet'),
        h('p', null, ra.found
          ? `${ra.install!.cores.length} cores installed. Add more from RetroArch’s Online Updater.`
          : 'In Desktop Mode, open Discover and install RetroArch, or install it from Steam. retroGG will find it on its own.')),
      h('li', { class: 'step' }, h('span', { class: 'step__n', 'aria-hidden': 'true' }, '3'), h('b', null, 'Add your games'),
        h('p', null, 'Copy ROMs into ', h('span', { class: 'mono' }, p.roms), ' and scan, or use Add games. Folders on an SD card can be scanned where they are.')),
      h('li', { class: 'step' }, h('span', { class: 'step__n', 'aria-hidden': 'true' }, '4'), h('b', null, 'Optional: RetroAchievements'),
        h('p', null, 'Connect your account in Settings to see achievements and earn them while you play.')),
    ),
  );
  return { el, title: 'Welcome', ctx: 'No games yet', initialFocus: () => scan };
}
