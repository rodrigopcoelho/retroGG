// Library, Favorites and Recently Played: one shelf with filters that work from the D-pad.
// Selects are "cyclers": press A to step through the options.

import { card, row } from '../components';
import { h, svg, fmtDuration } from '../dom';
import { focus, focused, candidates } from '../nav';
import { navigate, type Route, type View } from '../router';
import { store, consoleOf, byTitle, FAMILIES, FAMILY_LABEL } from '../store';
import type { Game } from '../types';
import { toggleFavorite } from './game';

const PAGE = 90;

type Sort = 'title' | 'year' | 'added' | 'played';
const SORTS: [Sort, string][] = [['title', 'A to Z'], ['year', 'Release date'], ['added', 'Recently added'], ['played', 'Recently played']];
const YEARS: [string, string, (y: number | null) => boolean][] = [
  ['all', 'Any year', () => true],
  ['70s', '1970s', (y) => !!y && y < 1980],
  ['80s', '1980s', (y) => !!y && y >= 1980 && y < 1990],
  ['90s', '1990s', (y) => !!y && y >= 1990 && y < 2000],
  ['00s', '2000s', (y) => !!y && y >= 2000 && y < 2010],
  ['10s', '2010s and later', (y) => !!y && y >= 2010],
  ['none', 'Year unknown', (y) => !y],
];

// Filters survive navigation, so B from a game returns to the same shelf.
const state = {
  query: '',
  family: 'all' as string,
  console: 'all' as string,
  year: 'all',
  sort: 'title' as Sort,
  favOnly: false,
  view: null as null | 'grid' | 'list',
};

const openGame = (g: Game, from: HTMLElement) => navigate({ name: 'game', params: { id: g.id } }, { from });

export function renderLibrary(route: Route): View {
  const mode = route.name as 'library' | 'favorites' | 'recent';
  const p = route.params ?? {};
  if (p.console) {
    state.console = String(p.console);
    state.family = store.consoles.get(state.console)?.family ?? 'all';
    state.query = '';
  }
  if (p.family) { state.family = String(p.family); state.console = 'all'; }
  if (p.sort) state.sort = p.sort as Sort;
  if (!state.view) state.view = store.settings.defaultView;

  const titleText = mode === 'favorites' ? 'Favorites' : mode === 'recent' ? 'Recently played' : 'Library';
  const countEl = h('span', { class: 'count num', 'aria-live': 'polite' });
  const results = h('div');

  const search = h('input', { type: 'search', placeholder: 'Search your games', 'aria-label': 'Search games', value: state.query, 'data-nav': true, 'data-key': 'search' });
  search.addEventListener('input', () => { state.query = search.value; draw(); });

  const chip = (label: string | (Node | string)[], pressed: boolean, onPress: () => void, key: string, color?: string) =>
    h('button', { class: 'chip slot', 'data-nav': true, 'data-key': key, 'aria-pressed': String(pressed), style: color ? `--c:${color}` : undefined, onclick: onPress }, label);

  const toolbar = h('div', { class: 'toolbar' });
  const drawToolbar = () => {
    const keep = (focused()?.closest('[data-key]') as HTMLElement | null)?.dataset.key;
    const familyChips = mode === 'library' || mode === 'favorites' || mode === 'recent'
      ? ['all', ...FAMILIES].filter((f) => f === 'all' || store.games.some((g) => consoleOf(g)?.family === f))
      : [];
    const consolesInFamily = [...store.consoles.values()].filter((c) => (state.family === 'all' || c.family === state.family) && store.games.some((g) => g.consoleId === c.id));
    const hasUnsorted = store.games.some((g) => g.needsReview);
    const consoleLabel = state.console === 'unknown' ? 'Unsorted' : state.console === 'all' ? 'Every console' : store.consoles.get(state.console)?.short ?? 'Every console';
    const cycleConsole = () => {
      const ids = ['all', ...consolesInFamily.map((c) => c.id), ...(hasUnsorted && state.family === 'all' ? ['unknown'] : [])];
      state.console = ids[(ids.indexOf(state.console) + 1) % ids.length];
      drawToolbar(); draw();
    };
    toolbar.replaceChildren(
      h('div', { class: 'toolbar__row', 'data-row': true },
        h('label', { class: 'field slot' }, svg('search'), search),
        chip([svg(state.view === 'grid' ? 'grid' : 'list'), state.view === 'grid' ? 'Grid' : 'List'], false, () => { state.view = state.view === 'grid' ? 'list' : 'grid'; drawToolbar(); draw(); }, 'view'),
        mode !== 'recent' ? chip([h('span', { class: 'k' }, 'Sort'), SORTS.find((s) => s[0] === state.sort)![1]], false, () => {
          state.sort = SORTS[(SORTS.findIndex((s) => s[0] === state.sort) + 1) % SORTS.length][0]; drawToolbar(); draw();
        }, 'sort') : null,
        chip([h('span', { class: 'k' }, 'Year'), YEARS.find((y) => y[0] === state.year)![1]], state.year !== 'all', () => {
          state.year = YEARS[(YEARS.findIndex((y) => y[0] === state.year) + 1) % YEARS.length][0]; drawToolbar(); draw();
        }, 'year'),
        mode === 'library' ? chip([svg(state.favOnly ? 'starFill' : 'star'), 'Favorites'], state.favOnly, () => { state.favOnly = !state.favOnly; drawToolbar(); draw(); }, 'fav') : null,
      ),
      h('div', { class: 'toolbar__row', 'data-row': true },
        familyChips.map((f) => chip(f === 'all' ? 'All games' : FAMILY_LABEL[f], state.family === f, () => { state.family = f; state.console = 'all'; drawToolbar(); draw(); }, `fam-${f}`)),
        h('span', { class: 'toolbar__sep', 'aria-hidden': 'true' }),
        chip([h('span', { class: 'sw', style: `--c:${store.consoles.get(state.console)?.color ?? 'var(--muted)'}` }), consoleLabel, svg('cycle')], state.console !== 'all', cycleConsole, 'console'),
      ),
    );
    if (keep) {
      const el = toolbar.querySelector<HTMLElement>(`[data-key="${keep}"]`);
      if (el) focus(el, { scroll: false });
    }
  };

  const filtered = (): Game[] => {
    const q = state.query.trim().toLowerCase();
    const yr = YEARS.find((y) => y[0] === state.year)![2];
    let list = store.games.filter((g) => {
      if (mode === 'favorites' && !g.favorite) return false;
      if (mode === 'recent' && !g.lastPlayed) return false;
      if (state.favOnly && mode === 'library' && !g.favorite) return false;
      if (state.console === 'unknown' && !g.needsReview) return false;
      if (state.console !== 'all' && state.console !== 'unknown' && g.consoleId !== state.console) return false;
      if (state.family !== 'all' && consoleOf(g)?.family !== state.family) return false;
      if (!yr(g.year)) return false;
      if (q && !(`${g.title} ${g.fileName} ${g.developer ?? ''} ${consoleOf(g)?.short ?? ''}`.toLowerCase().includes(q))) return false;
      return true;
    });
    const sort = mode === 'recent' ? 'played' : state.sort;
    list = list.sort(byTitle);
    if (sort === 'year') list.sort((a, b) => (a.year ?? 9999) - (b.year ?? 9999));
    if (sort === 'added') list.sort((a, b) => b.addedAt - a.addedAt);
    if (sort === 'played') list.sort((a, b) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0));
    return list;
  };

  let observer: IntersectionObserver | null = null;
  const draw = () => {
    const list = filtered();
    countEl.textContent = String(list.length);
    countEl.setAttribute('aria-label', `${list.length} games`);
    if (!list.length) {
      const anyFilter = state.query || state.family !== 'all' || state.console !== 'all' || state.year !== 'all' || state.favOnly;
      results.replaceChildren(h('div', { class: 'empty' },
        h('p', { class: 'empty__title' }, mode === 'favorites' && !anyFilter ? 'No favorites yet' : mode === 'recent' && !anyFilter ? 'Nothing played yet' : 'No games match'),
        h('p', null, mode === 'favorites' && !anyFilter ? 'Press Y on any game to keep it here.' : mode === 'recent' && !anyFilter ? 'Games you launch from retroGG show up here.' : 'Try another console or clear the search.'),
        anyFilter ? h('button', { class: 'btn slot', 'data-nav': true, onclick: () => { Object.assign(state, { query: '', family: 'all', console: 'all', year: 'all', favOnly: false }); search.value = ''; drawToolbar(); draw(); } }, 'Clear filters') : null,
      ));
      return;
    }
    // Large libraries render in pages: the next page is added just before you reach it, so
    // a 3,000-game library never builds 3,000 cards (and their artwork) up front.
    const isList = state.view === 'list';
    const box = isList
      ? h('div', { class: 'list' },
          h('div', { class: 'list__head', 'aria-hidden': 'true' }, h('span'), h('span', null, 'Title'), h('span', null, 'Console'), h('span', null, 'Year'), h('span', null, 'Last played'), h('span', { style: 'text-align:right' }, store.ra.connected ? 'Progress' : 'Time')))
      : h('div', { class: 'grid' });
    const sentinel = h('div', { 'aria-hidden': 'true', style: 'height:1px' });
    let shown = 0;
    const more = () => {
      const next = list.slice(shown, shown + PAGE);
      shown += next.length;
      box.append(...next.map((g) => (isList ? row(g, openGame) : card(g, openGame))));
      if (shown >= list.length) observer?.disconnect();
    };
    observer?.disconnect();
    observer = new IntersectionObserver((entries) => { if (entries.some((e) => e.isIntersecting)) more(); },
      { root: document.getElementById('main'), rootMargin: '0px 0px 900px 0px' });
    more();
    results.replaceChildren(box, sentinel);
    if (shown < list.length) observer.observe(sentinel);
  };

  const sub = mode === 'recent'
    ? `${fmtDuration(store.games.reduce((a, g) => a + g.playtime, 0))} played in total`
    : mode === 'favorites' ? 'Press Y on any game to add or remove it.' : `${store.consoles.size ? new Set(store.games.map((g) => g.consoleId)).size : 0} consoles`;

  const el = h('section', null,
    h('header', { class: 'page-head', 'data-top': true },
      h('div', null, h('h1', { class: 'page-title' }, titleText), h('p', { class: 'page-sub' }, sub)),
      countEl,
    ),
    toolbar,
    results,
  );

  // A hairline under the toolbar once it sticks.
  const stage = document.getElementById('main')!;
  const onScroll = () => toolbar.classList.toggle('is-stuck', stage.scrollTop > 90);
  stage.addEventListener('scroll', onScroll, { passive: true });

  drawToolbar();
  draw();

  return {
    el,
    title: titleText,
    ctx: `${store.games.length} games in your library`,
    hints: [{ b: 'y', label: 'Favorite' }, { b: 'x', label: 'Search' }, { b: 'select', label: 'Grid / list' }],
    initialFocus: () => (p.search ? search : results.querySelector<HTMLElement>('[data-nav]') ?? candidates(toolbar)[0]),
    refresh: () => { drawToolbar(); draw(); },
    onButton: (b) => {
      if (b === 'x') { focus(search); search.select(); return true; }
      if (b === 'select') { state.view = state.view === 'grid' ? 'list' : 'grid'; drawToolbar(); draw(); return true; }
      if (b === 'y') {
        const id = focused()?.closest<HTMLElement>('[data-game]')?.dataset.game;
        const g = id ? store.games.find((x) => x.id === Number(id)) : null;
        if (g) { toggleFavorite(g); return true; }
      }
      if (b === 'b' && document.activeElement === search && search.value) { search.value = ''; state.query = ''; draw(); return true; }
      return false;
    },
    destroy: () => { stage.removeEventListener('scroll', onScroll); observer?.disconnect(); },
  };
}
