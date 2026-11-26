// Consoles: every system retroGG knows, grouped by maker, each a cartridge in its media colour
// with real facts: games owned, the core that will run them, and BIOS needs.

import { h } from '../dom';
import { navigate, type View } from '../router';
import { store, FAMILIES, FAMILY_LABEL } from '../store';

export function renderConsoles(): View {
  const counts = new Map<string, number>();
  store.games.forEach((g) => counts.set(g.consoleId, (counts.get(g.consoleId) ?? 0) + 1));
  const installed = store.retroarch.install?.cores ?? [];
  const preferred = store.settings.retroarch.preferredCores;
  const coreFor = (id: string) => {
    const c = store.consoles.get(id)!;
    const pref = preferred[id];
    if (pref && installed.includes(pref)) return pref;
    return c.cores.find((x) => installed.includes(x)) ?? null;
  };
  const unsorted = store.games.filter((g) => g.needsReview).length;

  const el = h('section', null,
    h('header', { class: 'page-head', 'data-top': true },
      h('div', null,
        h('h1', { class: 'page-title' }, 'Consoles'),
        h('p', { class: 'page-sub' }, `${[...counts.keys()].filter((k) => store.consoles.has(k)).length} of ${store.consoles.size} systems on your shelf`),
      ),
    ),
    FAMILIES.map((f) => {
      const list = [...store.consoles.values()].filter((c) => c.family === f).sort((a, b) => a.year - b.year);
      return h('section', { class: 'family', 'aria-label': FAMILY_LABEL[f] },
        h('div', { class: 'sec-head' }, h('h2', { class: 'h2' }, FAMILY_LABEL[f]), h('span', { class: 'rule' }),
          h('span', { class: 'muted', style: 'font-size:14px' }, `${list.reduce((a, c) => a + (counts.get(c.id) ?? 0), 0)} games`)),
        h('div', { class: 'consoles-strip' }, list.map((c) => {
          const n = counts.get(c.id) ?? 0;
          const core = coreFor(c.id);
          const info = !store.retroarch.found ? 'RetroArch not found' : core ? `Runs on ${core}` : 'No core installed';
          return h('button', {
            class: `cart slot${n ? '' : ' is-empty'}`, 'data-nav': true, 'data-key': `c-${c.id}`, style: `--media:${c.color}`,
            onclick: () => navigate({ name: 'library', params: { console: c.id } }),
          },
            h('span', { class: 'cart__name' }, c.short),
            h('span', { class: 'cart__info' }, `${c.year} · ${info}${c.bios ? ' · needs BIOS' : ''}`),
            h('span', { class: 'cart__count num' }, String(n), h('small', null, n === 1 ? 'game' : 'games')),
          );
        })),
      );
    }),
    unsorted ? h('section', { class: 'family' },
      h('div', { class: 'sec-head' }, h('h2', { class: 'h2' }, 'Unsorted'), h('span', { class: 'rule' })),
      h('div', { class: 'consoles-strip' },
        h('button', { class: 'cart slot', 'data-nav': true, 'data-key': 'c-unknown', style: '--media:var(--led)', onclick: () => navigate({ name: 'library', params: { console: 'unknown' } }) },
          h('span', { class: 'cart__name' }, 'Needs a console'),
          h('span', { class: 'cart__info' }, 'retroGG couldn’t tell what these are for'),
          h('span', { class: 'cart__count num' }, String(unsorted), h('small', null, 'files'))),
      )) : null,
  );
  return { el, title: 'Consoles', ctx: `${store.retroarch.install?.cores.length ?? 0} RetroArch cores installed` };
}
