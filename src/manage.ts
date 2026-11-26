// Manage: per-game settings and file management in a side sheet.

import { getApi } from './api';
import { confirmDialog, cycleValue, errorText, openSheet, setRow, toast, toggle } from './components';
import { h, fill } from './dom';
import { focus } from './nav';
import { back, reload } from './router';
import { store, consoleOf, upsertGame, changed } from './store';
import type { GameDetail } from './types';

export function openManage(d: GameDetail) {
  const api = getApi();
  let g = d.game;
  const sheet = openSheet({ title: 'Manage', sub: g.title });
  let dirty = false;

  const apply = async (patch: Record<string, unknown>, msg?: string) => {
    try {
      g = await api.updateGame(g.id, patch);
      upsertGame(g);
      dirty = true;
      if (msg) toast(msg, 'info', 2400);
    } catch (e) {
      toast(errorText(e), 'error');
    }
  };

  const draw = (keep?: string) => {
    const c = consoleOf(g);
    const all = [...store.consoles.values()].sort((a, b) => a.family.localeCompare(b.family) || a.year - b.year);
    const cores = c ? c.cores.filter((x) => store.retroarch.install?.cores.includes(x)) : [];
    const coreLabel = g.coreOverride ?? `Automatic${d.core && !g.coreOverride ? ` (${d.core})` : ''}`;

    const completed = setRow({
      label: 'Completed', desc: 'Shows a check on the game’s card.', value: toggle(g.completed), id: 'm-done',
      onPress: async () => {
        try { g = await api.setFlag(g.id, 'completed', !g.completed); upsertGame(g); dirty = true; draw('m-done'); } catch (e) { toast(errorText(e), 'error'); }
      },
    });
    completed.setAttribute('aria-pressed', String(g.completed));

    fill(sheet.body, 
      h('p', { class: 'h2', style: 'margin:6px 0 4px' }, 'Playing'),
      setRow({
        label: 'Console', id: 'm-console',
        desc: g.needsReview ? 'retroGG couldn’t tell. Press A to step through consoles.' : 'Change it if retroGG guessed wrong.',
        value: cycleValue(c?.short ?? 'Choose'),
        onPress: async () => {
          const i = all.findIndex((x) => x.id === g.consoleId);
          const next = all[(i + 1) % all.length];
          await apply({ consoleId: next.id });
          draw('m-console');
        },
      }),
      setRow({
        label: 'Emulator core', id: 'm-core',
        desc: cores.length ? 'Automatic uses your preference for this console.' : 'No core for this console is installed in RetroArch.',
        value: cycleValue(coreLabel),
        onPress: cores.length ? async () => {
          const opts = [null, ...cores];
          const i = opts.indexOf(g.coreOverride);
          await apply({ coreOverride: opts[(i + 1) % opts.length] });
          draw('m-core');
        } : undefined,
      }),
      completed,
      h('p', { class: 'h2', style: 'margin:26px 0 4px' }, 'Details'),
      setRow({ label: 'Edit title and details', desc: 'Title, year, developer, publisher, genre and description.', id: 'm-edit', onPress: () => editForm() }),
      setRow({
        label: 'Fetch box art and details again', id: 'm-refetch',
        desc: store.ra.connected ? 'Box art from libretro thumbnails; details from RetroAchievements.' : 'Box art from libretro thumbnails.',
        onPress: async () => { await api.refreshMetadata(g.id); toast('Looking for artwork in the background'); },
      }),
      h('p', { class: 'h2', style: 'margin:26px 0 4px' }, 'File'),
      setRow({ label: 'Show in folder', desc: h('span', { class: 'mono' }, g.path), onPress: () => api.reveal(g.path).catch((e) => toast(errorText(e), 'error')) }),
      setRow({
        label: 'Remove from library', desc: 'The game file stays on disk; only retroGG forgets it.', id: 'm-remove',
        onPress: async () => {
          const ok = await confirmDialog({ title: `Remove ${g.title}?`, body: `It leaves your library, along with its favorite and play history. The file stays where it is:\n${g.path}`, confirm: 'Remove from library', danger: true });
          if (!ok) return;
          try {
            await api.removeFromLibrary(g.id);
            store.games = store.games.filter((x) => x.id !== g.id);
            changed();
            dirty = false;
            sheet.close();
            toast(`${g.title} removed from your library`);
            back();
          } catch (e) { toast(errorText(e), 'error'); }
        },
      }),
    );
    fill(sheet.foot, h('button', { class: 'btn btn--on slot', 'data-nav': true, onclick: sheet.close }, 'Done'));
    if (keep) {
      const el = sheet.body.querySelector<HTMLElement>(`#${keep}`);
      if (el) focus(el, { scroll: false });
    }
  };

  const editForm = () => {
    const field = (label: string, key: string, value: string | number | null, hint?: string, area = false) => {
      const input = area
        ? h('textarea', { name: key, 'data-nav': true }, value == null ? '' : String(value))
        : h('input', { name: key, value: value == null ? '' : String(value), 'data-nav': true, inputmode: key === 'year' ? 'numeric' : undefined });
      return h('label', { class: 'input' }, h('span', null, label), input, hint ? h('small', null, hint) : null);
    };
    const form = h('form', { class: 'form', onsubmit: (e: Event) => e.preventDefault() },
      field('Title', 'title', g.title),
      field('Year', 'year', g.year, 'Four digits, or leave empty.'),
      field('Developer', 'developer', g.developer),
      field('Publisher', 'publisher', g.publisher),
      field('Genre', 'genre', g.genre),
      field('Description', 'description', g.description, undefined, true),
      h('p', { class: 'muted', style: 'font-size:13px' }, 'On Steam Deck, press STEAM + X to open the keyboard. Your edits are never overwritten by automatic details.'),
    );
    fill(sheet.body, form);
    const saveBtn = h('button', { class: 'btn btn--on slot', 'data-nav': true, onclick: async () => {
      const v = (k: string) => (form.elements.namedItem(k) as HTMLInputElement).value.trim();
      const year = v('year');
      if (year && !/^\d{4}$/.test(year)) { toast('The year needs four digits, like 1994.', 'error'); return; }
      await apply({
        title: v('title') || g.title, year: year ? Number(year) : null, developer: v('developer') || null,
        publisher: v('publisher') || null, genre: v('genre') || null, description: v('description') || null,
      }, 'Details saved');
      draw('m-edit');
    } }, 'Save details');
    fill(sheet.foot, h('button', { class: 'btn btn--ghost slot', 'data-nav': true, onclick: () => draw('m-edit') }, 'Cancel'), saveBtn);
    focus(form.querySelector<HTMLElement>('[data-nav]')!, { instant: true });
  };

  draw();
  // Refresh the page underneath when the sheet closes after changes.
  const observer = new MutationObserver(() => {
    if (!sheet.el.isConnected) {
      observer.disconnect();
      if (dirty) { changed(); reload(); }
    }
  });
  observer.observe(document.getElementById('layer')!, { childList: true });
}
