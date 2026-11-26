// Shared pieces: covers (with the blank cartridge label), cards, rows, toasts, dialogs, sheets.

import gsap from 'gsap';
import { getApi } from './api';
import { h, svg, fmtAgo, fmtDuration } from './dom';
import { closeLayer, popLayer, pushLayer, type ButtonHandler } from './nav';
import { store, consoleOf } from './store';
import type { Game } from './types';

export const ease = 'power3.out';
export const seatEase = 'expo.out';

export function reduced(): boolean {
  return document.documentElement.classList.contains('reduce') || matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** Cover art, or a designed blank cartridge label when there is none (or it fails to load). */
export function cover(g: Game, opts: { big?: boolean; eager?: boolean } = {}): HTMLElement {
  const wrap = h('div', { class: 'cover-fill', style: 'position:absolute;inset:0' });
  const src = getApi().coverSrc(g.coverPath);
  const label = () => blankLabel(g, opts.big);
  if (!src) {
    wrap.append(label());
    return wrap;
  }
  const img = h('img', {
    src,
    alt: '',
    loading: opts.eager ? 'eager' : 'lazy',
    decoding: 'async',
    draggable: 'false',
  });
  img.addEventListener('error', () => img.replaceWith(label()), { once: true });
  wrap.append(img);
  return wrap;
}

export function blankLabel(g: Game, big = false): HTMLElement {
  const c = consoleOf(g);
  return h('div', { class: `label${big ? ' label--big' : ''}`, 'aria-hidden': 'true' },
    h('div', { class: 'label__grip' }),
    h('div', { class: 'label__face' },
      h('span', { class: 'label__sys' }, c?.short ?? 'Unsorted'),
      h('span', { class: 'label__title' }, g.title),
      h('span', { class: 'label__file' }, g.fileName),
    ),
  );
}

/** "Castlevania - Symphony of the Night" -> title + subtitle line (screen readers hear a colon). */
export function titleNodes(t: string): (Node | string)[] {
  const m = /^(.{3,}?)(?:\s+-\s+|:\s+)(.+)$/.exec(t);
  if (!m) return [t];
  return [m[1], h('span', { class: 'sr' }, ': '), h('span', { class: 'subtitle' }, m[2])];
}

export function mediaColor(g: Game): string {
  return consoleOf(g)?.color ?? '#8f8f8f';
}

export function raPill(g: Game): HTMLElement | null {
  if (!store.ra.connected || !g.raTotal) return null;
  const done = g.raUnlocked ?? 0;
  const pct = Math.round((done / g.raTotal) * 100);
  const mastered = done >= g.raTotal;
  return h('div', { class: `ra${mastered ? ' is-mastered' : ''}`, title: `${done} of ${g.raTotal} achievements` },
    svg('trophy'),
    h('span', { class: 'ra__bar' }, h('i', { style: `width:${pct}%` })),
    h('span', { class: 'num' }, `${pct}%`),
  );
}

export function card(g: Game, onOpen: (g: Game, from: HTMLElement) => void): HTMLElement {
  const c = consoleOf(g);
  const art = h('div', { class: 'card__art' }, cover(g),
    h('div', { class: 'flags' },
      g.favorite ? h('span', { class: 'flag', title: 'Favorite' }, svg('starFill')) : null,
      g.completed ? h('span', { class: 'flag', title: 'Completed' }, svg('check')) : null,
      g.needsReview ? h('span', { class: 'flag flag--led', title: 'Needs a console' }, '?') : null,
    ),
    raPill(g),
  );
  const meta = [c?.short ?? 'Unsorted', g.year ? String(g.year) : null].filter(Boolean).join(' · ');
  const el = h('button', {
    class: `card${g.missing ? ' is-missing' : ''}`,
    'data-nav': true,
    'data-game': g.id,
    style: `--media:${mediaColor(g)}`,
  },
    h('div', { class: 'card__well' }, art),
    h('div', { class: 'card__body' },
      h('span', { class: 'card__title' }, g.title),
      h('span', { class: 'card__meta' }, h('i', { class: 'sw' }), h('span', null, meta)),
      h('span', { class: 'sr' }, [g.favorite && 'favorite', g.completed && 'completed', g.missing && 'file missing', g.needsReview && 'needs a console'].filter(Boolean).join(', ')),
    ),
  );
  el.addEventListener('click', () => onOpen(g, art));
  return el;
}

export function row(g: Game, onOpen: (g: Game, from: HTMLElement) => void): HTMLElement {
  const c = consoleOf(g);
  const art = h('div', { class: 'row__art' }, cover(g));
  const ra = store.ra.connected && g.raTotal ? `${g.raUnlocked ?? 0}/${g.raTotal}` : '';
  const el = h('button', { class: 'row slot', 'data-nav': true, 'data-game': g.id, style: `--media:${mediaColor(g)}` },
    art,
    h('span', null,
      h('span', { class: 'row__title', style: 'display:block' }, g.title, g.favorite ? ' ★' : ''),
      h('span', { class: 'row__sub' }, g.missing ? 'File missing' : g.developer ?? g.fileName),
    ),
    h('span', { class: 'row__sub' }, h('i', { class: 'sw' }), c?.short ?? 'Unsorted'),
    h('span', { class: 'row__sub num' }, g.year ?? '—'),
    h('span', { class: 'row__sub' }, g.lastPlayed ? fmtAgo(g.lastPlayed) : 'Not played'),
    h('span', { class: 'row__sub num', style: 'text-align:right' }, ra || (g.playtime ? fmtDuration(g.playtime) : '')),
  );
  el.addEventListener('click', () => onOpen(g, art));
  return el;
}

// ---------------------------------------------------------------- toasts

export function toast(msg: string | Node, kind: 'info' | 'error' | 'gg' = 'info', ms = 4200) {
  const host = document.getElementById('toasts')!;
  const el = h('div', { class: `toast${kind === 'error' ? ' toast--error' : ''}` }, msg);
  host.append(el);
  if (!reduced()) gsap.from(el, { y: 16, opacity: 0, duration: 0.4, ease });
  setTimeout(() => {
    gsap.to(el, { opacity: 0, y: 8, duration: reduced() ? 0 : 0.3, onComplete: () => el.remove() });
  }, kind === 'error' ? Math.max(ms, 7000) : ms);
}

export function errorText(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e instanceof Error) return e.message;
  return 'Something went wrong.';
}

// ---------------------------------------------------------------- dialogs & sheets

export function confirmDialog(o: { title: string; body: string | Node; confirm: string; cancel?: string; danger?: boolean }): Promise<boolean> {
  return new Promise((resolve) => {
    const layer = document.getElementById('layer')!;
    const scrim = h('div', { class: 'scrim' });
    let done = false;
    const finish = (v: boolean) => {
      if (done) return;
      done = true;
      popLayer(box);
      gsap.to([box, scrim], { opacity: 0, duration: reduced() ? 0 : 0.18, onComplete: () => { box.remove(); scrim.remove(); } });
      resolve(v);
    };
    const yes = h('button', { class: `btn slot${o.danger ? ' btn--danger' : ' btn--on'}`, 'data-nav': true, 'data-autofocus': !o.danger || undefined, onclick: () => finish(true) }, o.confirm);
    const no = h('button', { class: 'btn btn--ghost slot', 'data-nav': true, 'data-autofocus': o.danger || undefined, onclick: () => finish(false) }, o.cancel ?? 'Cancel');
    const box = h('div', { class: 'dialog', role: 'alertdialog', 'aria-modal': 'true', 'aria-labelledby': 'dlg-t' },
      h('h2', { class: 'dialog__title', id: 'dlg-t' }, o.title),
      h('div', { class: 'dialog__body' }, o.body),
      h('div', { class: 'dialog__actions', 'data-row': true }, no, yes),
    );
    scrim.addEventListener('click', () => finish(false));
    layer.append(scrim, box);
    if (!reduced()) {
      gsap.from(scrim, { opacity: 0, duration: 0.2 });
      gsap.from(box, { opacity: 0, y: 18, duration: 0.36, ease });
    }
    pushLayer(box, undefined, () => finish(false));
  });
}

export function alertDialog(title: string, body: string | Node) {
  return confirmDialog({ title, body, confirm: 'OK', cancel: 'Close' });
}

export interface Sheet {
  el: HTMLElement;
  body: HTMLElement;
  foot: HTMLElement;
  close: () => void;
}

export function openSheet(o: { title: string; sub?: string; onButton?: ButtonHandler; onClose?: () => void }): Sheet {
  const layer = document.getElementById('layer')!;
  const scrim = h('div', { class: 'scrim' });
  const body = h('div', { class: 'sheet__body' });
  const foot = h('div', { class: 'sheet__foot', 'data-row': true });
  const el = h('div', { class: 'sheet', role: 'dialog', 'aria-modal': 'true', 'aria-label': o.title },
    h('header', { class: 'sheet__head' },
      h('h2', { class: 'sheet__title' }, o.title),
      o.sub ? h('p', { class: 'muted', style: 'font-size:14px' }, o.sub) : null,
    ),
    body,
    foot,
  );
  let closed = false;
  const close = () => {
    if (closed) return;
    closed = true;
    popLayer(el);
    o.onClose?.();
    const d = reduced() ? 0 : 0.32;
    gsap.to(scrim, { opacity: 0, duration: d });
    gsap.to(el, { xPercent: 100, duration: d, ease: 'power3.in', onComplete: () => { el.remove(); scrim.remove(); } });
  };
  scrim.addEventListener('click', close);
  layer.append(scrim, el);
  if (!reduced()) {
    gsap.from(scrim, { opacity: 0, duration: 0.25 });
    gsap.from(el, { xPercent: 100, duration: 0.5, ease: seatEase });
  }
  pushLayer(el, o.onButton, close);
  return { el, body, foot, close };
}

export function closeTop() { closeLayer(); }

/** Settings-style row: label + description + value; A activates. */
export function setRow(o: { label: string; desc?: string | Node; value?: Node | string; onPress?: () => void; id?: string }): HTMLElement {
  const tag = o.onPress ? 'button' : 'div';
  const el = h(tag as 'button', {
    class: `set-row${o.onPress ? ' slot' : ' set-row--static'}`,
    'data-nav': o.onPress ? true : undefined,
    id: o.id,
    type: o.onPress ? 'button' : undefined,
  },
    h('span', null,
      h('span', { class: 'set-row__label', style: 'display:block' }, o.label),
      o.desc ? h('span', { class: 'set-row__desc', style: 'display:block' }, o.desc) : null,
    ),
    o.value !== undefined ? h('span', { class: 'set-row__val' }, o.value) : null,
  );
  if (o.onPress) el.addEventListener('click', o.onPress);
  return el;
}

export function toggle(on: boolean): HTMLElement {
  return h('span', { class: `toggle${on ? ' on' : ''}`, role: 'presentation' });
}

export function cycleValue(text: string): HTMLElement {
  return h('span', { class: 'cycle' }, text, svg('cycle'));
}
