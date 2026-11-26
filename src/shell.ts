// The frame around every view: the rail (sections + status) and the controller hint bar.

import { h, svg, ICONS } from './dom';
import { press } from './nav';
import { canGoBack, currentRoute, navigate, view, type Hint, type RouteName } from './router';
import { store } from './store';
import { openImport } from './importer';

const ITEMS: [RouteName, string, keyof typeof ICONS][] = [
  ['home', 'Home', 'home'],
  ['library', 'Library', 'library'],
  ['consoles', 'Consoles', 'consoles'],
  ['favorites', 'Favorites', 'star'],
  ['recent', 'Recently played', 'recent'],
  ['settings', 'Settings', 'settings'],
];

export const SECTION_ORDER = ITEMS.map((i) => i[0]);

export function applyTheme() {
  const root = document.documentElement;
  root.dataset.theme = store.settings.theme;
  root.classList.toggle('reduce', store.settings.reduceMotion);
  document.querySelector('meta[name="color-scheme"]')?.setAttribute('content', store.settings.theme === 'label' ? 'light' : 'dark');
}

export function refreshRail() {
  const rail = document.getElementById('rail')!;
  const active = currentRoute()?.name === 'game' ? null : currentRoute()?.name;
  const counts: Partial<Record<RouteName, number>> = {
    library: store.games.length,
    favorites: store.games.filter((g) => g.favorite).length,
  };
  const ra = store.retroarch;
  const ach = store.ra;
  rail.replaceChildren(
    h('div', { class: 'mark', 'aria-label': 'retroGG' }, h('span', null, 'retro'), h('b', null, 'GG'), h('i', { 'aria-hidden': 'true' })),
    h('ul', { class: 'rail__list' }, ITEMS.map(([name, label, icon]) => h('li', null,
      h('button', {
        class: 'rail__item slot', 'data-nav': true, 'data-key': `rail-${name}`,
        'aria-current': active === name ? 'page' : undefined,
        onclick: () => navigate({ name }),
      }, svg(icon), h('span', null, label), counts[name] ? h('span', { class: 'rail__count num' }, String(counts[name])) : null),
    ))),
    h('div', { class: 'rail__foot' },
      h('button', { class: 'btn slot', 'data-nav': true, 'data-key': 'rail-add', style: 'width:100%;margin-bottom:6px', onclick: () => openImport({}) }, svg('plus'), h('span', null, 'Add games')),
      h('button', { class: 'status', 'data-nav': true, 'data-key': 'rail-ra', onclick: () => navigate({ name: 'settings', params: { section: 'retroarch' } }) },
        h('i', { class: `dot ${ra.found ? 'on' : 'warn'}` }),
        h('div', null, h('b', null, 'RetroArch'), ra.found ? `${ra.install!.cores.length} cores ready` : 'Not installed')),
      h('button', { class: 'status', 'data-nav': true, 'data-key': 'rail-ach', onclick: () => navigate({ name: 'settings', params: { section: 'achievements' } }) },
        h('i', { class: `dot ${ach.connected ? 'on' : ''}` }),
        h('div', null, h('b', null, 'Achievements'), ach.connected ? ach.username : 'Not connected')),
    ),
  );
}

const LABEL: Record<string, string> = { a: 'A', b: 'B', x: 'X', y: 'Y', lb: 'L1', rb: 'R1', start: '☰', select: '⧉' };

export function refreshHints() {
  const v = view();
  const hints: Hint[] = [{ b: 'a', label: 'Select' }];
  if (canGoBack()) hints.push({ b: 'b', label: 'Back' });
  hints.push(...(v?.hints ?? []));
  if (!hints.some((x) => x.b === 'lb')) hints.push({ b: 'lb', label: 'Sections' });
  const bar = document.getElementById('hints')!;
  bar.replaceChildren(
    h('span', { class: 'hints__ctx' }, v?.ctx ?? ''),
    ...hints.map((x) => h('button', { class: 'hint', tabindex: -1, onclick: () => press(x.b) },
      h('span', { class: `glyph${x.b.length > 1 ? ' wide' : ''}`, 'aria-hidden': 'true' }, x.b === 'lb' ? 'L1 R1' : LABEL[x.b] ?? x.b.toUpperCase()),
      x.label)),
  );
}
