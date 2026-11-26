// The signature moment. PLAY lifts the cartridge out of the page, seats it into a lit slot,
// and the screen powers on like an old CRT while RetroArch starts. When the game closes the
// screen powers off and retroGG says "GG".

import gsap from 'gsap';
import { getApi } from './api';
import { alertDialog, cover, errorText, mediaColor, reduced, titleNodes, toast } from './components';
import { h, fmtDuration } from './dom';
import { popLayer, pushLayer } from './nav';
import { reload } from './router';
import { store, consoleOf, changed } from './store';
import type { Game } from './types';

let screen: HTMLElement | null = null;
let clock = 0;
let sessionId = 0;

export async function playGame(g: Game, from: HTMLElement | null) {
  if (store.running !== null) {
    toast('A game is already running. Quit it in RetroArch first.', 'error');
    return;
  }
  const api = getApi();
  const reduce = reduced();
  const c = consoleOf(g);
  const color = mediaColor(g);
  const vw = innerWidth;
  const vh = innerHeight;
  const w = Math.min(270, vw * 0.21);
  const hgt = w * (4 / 3);

  const top = vh * 0.7 - hgt;
  const cart = h('div', { class: 'power__cart', style: `width:${w}px;height:${hgt}px;left:${vw / 2 - w / 2}px;top:${top}px` }, cover(g, { big: true, eager: true }));
  const slot = h('div', { class: 'power__slot', style: `width:${w + 70}px;left:${vw / 2 - (w + 70) / 2}px;top:${top + hgt * 0.55 + hgt * 0.45 + 2}px;--led:${color}` });
  const line = h('div', { class: 'power__line' });
  const now = h('div', { class: 'power__now' });
  screen = h('div', { class: 'power', role: 'dialog', 'aria-modal': 'true', 'aria-label': `Playing ${g.title}` }, slot, cart, line, now);
  document.getElementById('layer')!.append(screen);
  pushLayer(screen, () => true);
  document.documentElement.classList.add('is-playing');

  // 1. Lift: the cover flies from where it was pressed to the middle, over the slot.
  const tl = gsap.timeline();
  if (!reduce) {
    const r = from?.getBoundingClientRect();
    gsap.set(screen, { backgroundColor: 'rgba(5,5,6,0)' });
    tl.to(screen, { backgroundColor: 'rgba(5,5,6,1)', duration: 0.4, ease: 'power2.out' }, 0);
    if (r) {
      tl.from(cart, { x: r.left - (vw / 2 - w / 2), y: r.top - top, scaleX: r.width / w, scaleY: r.height / hgt, transformOrigin: '0 0', duration: 0.6, ease: 'expo.out' }, 0);
    } else {
      tl.from(cart, { y: 30, opacity: 0, duration: 0.5, ease: 'expo.out' }, 0);
    }
    tl.from(slot, { scaleX: 0, duration: 0.45, ease: 'expo.out' }, 0.25);
    // 2. Seat: the cartridge drops into the slot and disappears below its edge.
    tl.to(cart, { y: hgt * 0.55, clipPath: 'inset(0 0 55% 0)', duration: 0.42, ease: 'power3.in' }, 0.72);
    tl.to(slot, { boxShadow: `0 0 40px 6px ${color}`, duration: 0.16, yoyo: true, repeat: 1 }, 1.1);
  }

  const session = ++sessionId;
  let launched: Awaited<ReturnType<typeof api.launchGame>>;
  try {
    launched = await api.launchGame(g.id);
  } catch (e) {
    tl.kill();
    // The cartridge comes back out and the error explains what to do.
    await gsap.to(cart, { y: 0, clipPath: 'inset(0 0 0% 0)', duration: reduce ? 0 : 0.4, ease: 'expo.out' });
    await gsap.to(screen, { opacity: 0, duration: reduce ? 0 : 0.3 });
    closeScreen();
    alertDialog('Couldn’t start the game', errorText(e));
    return;
  }

  store.running = g.id;
  // RetroArch may cover this window right away; never let a sleeping animation hold up state.
  await Promise.race([tl.then(), new Promise((r) => setTimeout(r, 1700))]);
  tl.progress(1);
  if (session !== sessionId || !screen) return; // the game already quit
  const started = Date.now();
  const clockEl = h('span', { class: 'power__clock num' }, '0:00');
  now.append(
    h('span', { class: 'power__led', 'aria-hidden': 'true' }),
    h('p', { class: 'power__kicker' }, `Now playing · ${c?.short ?? ''}`),
    h('h1', { class: 'power__title' }, titleNodes(g.title)),
    clockEl,
    h('p', { class: 'power__info' },
      'RetroArch is running it with ', h('span', { class: 'mono' }, launched.core), '. ',
      'Quit from RetroArch’s menu to come back here; your saves are kept in ', h('span', { class: 'mono' }, `Saves/${c?.short ?? ''}`), '.',
      launched.adoptedSaves ? ` ${launched.adoptedSaves} older save files were copied in from RetroArch.` : ''),
  );
  clock = window.setInterval(() => {
    const s = Math.floor((Date.now() - started) / 1000);
    clockEl.textContent = `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
  }, 1000);

  // 3. Power on: a bright line opens across the screen and the "now playing" card appears.
  if (reduce) {
    gsap.set(cart, { y: hgt * 0.55, clipPath: 'inset(0 0 55% 0)' });
    gsap.set(now, { opacity: 1 });
  } else {
    gsap.timeline()
      .to(line, { scaleX: 1, duration: 0.22, ease: 'power2.out' })
      .to(line, { scaleY: 60, opacity: 0, duration: 0.42, ease: 'power2.in' })
      .to(now, { opacity: 1, duration: 0.5 }, '-=0.1')
      .from(now.children, { y: 14, duration: 0.6, stagger: 0.05, ease: 'expo.out' }, '<');
  }
}

/** Called when RetroArch exits. Powers the screen off and records the session. */
export async function gameExited(p: { gameId: number; seconds: number; error: string | null }) {
  const g = store.games.find((x) => x.id === p.gameId);
  store.running = null;
  sessionId++;
  clearInterval(clock);
  if (screen) {
    const s = screen;
    const line = s.querySelector('.power__line')!;
    const now = s.querySelector('.power__now')!;
    if (!reduced() && !document.hidden) {
      await gsap.timeline()
        .to(now, { opacity: 0, scaleY: 0.02, duration: 0.25, ease: 'power2.in' })
        .set(line, { opacity: 1, scaleY: 1, scaleX: 1 })
        .to(line, { scaleX: 0, duration: 0.3, ease: 'power3.in' })
        .to(s, { opacity: 0, duration: 0.25 });
    }
    closeScreen();
  }
  if (p.error) {
    alertDialog('RetroArch closed unexpectedly', p.error);
  } else if (g && p.seconds >= 10) {
    toast(h('span', null, h('span', { class: 'toast__gg' }, 'GG'), h('br'), `${fmtDuration(p.seconds)} of ${g.title}`), 'gg', 5200);
  }
  try {
    store.games = await getApi().listGames();
    changed();
    reload();
  } catch { /* the library refreshes on the next event */ }
}

export function gameStarted(p: { gameId: number }) {
  store.running = p.gameId;
  document.documentElement.classList.add('is-playing');
}

function closeScreen() {
  if (screen) {
    popLayer(screen);
    screen.remove();
    screen = null;
  }
  document.documentElement.classList.remove('is-playing');
}
