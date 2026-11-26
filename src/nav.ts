// Controller-first navigation. Every interactive element carries `data-nav`; the D-pad moves
// focus to the nearest element in that direction (spatial navigation), A presses it, B goes
// back. Keyboard, mouse and touch all feed the same model.

export type Button = 'up' | 'down' | 'left' | 'right' | 'a' | 'b' | 'x' | 'y' | 'lb' | 'rb' | 'lt' | 'rt' | 'start' | 'select';
export type Dir = 'up' | 'down' | 'left' | 'right';
export type ButtonHandler = (b: Button, repeat: boolean) => boolean | void;

interface Layer {
  root: HTMLElement;
  onButton?: ButtonHandler;
  restore: HTMLElement | null;
}

const layers: Layer[] = [];
let viewHandler: ButtonHandler | null = null;
let globalHandler: ButtonHandler | null = null;
let current: HTMLElement | null = null;
const memory = new Map<string, HTMLElement>();
const html = document.documentElement;

export function setViewHandler(h: ButtonHandler | null) { viewHandler = h; }
export function setGlobalHandler(h: ButtonHandler) { globalHandler = h; }
export function focused() { return current && current.isConnected ? current : null; }

function scopeRoot(): HTMLElement {
  return layers.length ? layers[layers.length - 1].root : document.getElementById('app')!;
}

function visible(el: HTMLElement): boolean {
  if ((el as HTMLButtonElement).disabled) return false;
  if (el.closest('[inert],[hidden],[aria-hidden="true"]')) return false;
  const r = el.getBoundingClientRect();
  return r.width > 0 && r.height > 0;
}

export function candidates(root: ParentNode = scopeRoot()): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>('[data-nav]')].filter(visible);
}

function zoneOf(el: Element | null): string {
  return (el?.closest('[data-zone]') as HTMLElement | null)?.dataset.zone ?? 'main';
}

/** Focus an element and keep it in view. */
export function focus(el: HTMLElement | null, opts: { scroll?: boolean; instant?: boolean } = {}) {
  if (!el) return;
  if (current && current !== el) current.classList.remove('is-focus');
  current = el;
  memory.set(zoneOf(el), el);
  el.classList.add('is-focus');
  if (document.activeElement !== el) el.focus({ preventScroll: true });
  if (opts.scroll !== false) reveal(el, opts.instant);
}

function reveal(el: HTMLElement, instant = false) {
  const behavior: ScrollBehavior = instant || html.classList.contains('reduce') ? 'auto' : 'smooth';
  const row = el.closest<HTMLElement>('.shelf__row');
  if (row) {
    const r = el.getBoundingClientRect();
    const c = row.getBoundingClientRect();
    const pad = 40;
    if (r.left < c.left + pad) row.scrollBy({ left: r.left - c.left - pad, behavior });
    else if (r.right > c.right - pad) row.scrollBy({ left: r.right - c.right + pad, behavior });
  }
  const scroller = el.closest<HTMLElement>('.stage, .sheet__body');
  if (!scroller) return;
  // Anything inside the hero or first block: show the page top.
  if (el.closest('[data-top]')) {
    scroller.scrollTo({ top: 0, behavior });
    return;
  }
  const r = el.getBoundingClientRect();
  const c = scroller.getBoundingClientRect();
  const topPad = parseFloat(getComputedStyle(scroller).scrollPaddingTop) || 24;
  const bottomPad = 40;
  if (r.top < c.top + topPad) scroller.scrollBy({ top: r.top - c.top - topPad, behavior });
  else if (r.bottom > c.bottom - bottomPad) scroller.scrollBy({ top: r.bottom - c.bottom + bottomPad, behavior });
}

function clippedOut(el: HTMLElement, r: DOMRect): boolean {
  const row = el.closest<HTMLElement>('.shelf__row');
  if (!row) return false;
  const c = row.getBoundingClientRect();
  return r.right < c.left + 20 || r.left > c.right - 20;
}

/** Nearest element in a direction: distance along the axis plus a penalty for misalignment. */
export function move(dir: Dir): boolean {
  const all = candidates();
  const from = focused();
  if (!from || !all.includes(from)) {
    const z = memory.get('main');
    focus(z && all.includes(z) ? z : all.find((e) => zoneOf(e) === 'main') ?? all[0]);
    return true;
  }
  const a = from.getBoundingClientRect();
  const ax = a.left + a.width / 2;
  const ay = a.top + a.height / 2;
  const fromRow = from.closest('[data-row]');
  const fromZone = zoneOf(from);
  let best: HTMLElement | null = null;
  let bestScore = Infinity;
  for (const el of all) {
    if (el === from) continue;
    const b = el.getBoundingClientRect();
    if ((dir === 'up' || dir === 'down') && clippedOut(el, b)) continue;
    const bx = b.left + b.width / 2;
    const by = b.top + b.height / 2;
    let primary: number;
    let secondary: number;
    if (dir === 'right' || dir === 'left') {
      primary = dir === 'right' ? b.left - a.right : a.left - b.right;
      if (primary < -a.width * 0.5) continue;
      const overlap = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
      secondary = overlap > Math.min(a.height, b.height) * 0.3 ? 0 : Math.abs(by - ay);
    } else {
      primary = dir === 'down' ? b.top - a.bottom : a.top - b.bottom;
      if (primary < -a.height * 0.5) continue;
      const overlap = Math.min(a.right, b.right) - Math.max(a.left, b.left);
      secondary = overlap > 0 ? Math.abs(bx - ax) * 0.25 : Math.abs(bx - ax);
    }
    let score = Math.max(primary, 0) + secondary * 2.2;
    // Stay inside a horizontal row (shelf, toolbar) when moving sideways.
    if ((dir === 'left' || dir === 'right') && fromRow && el.closest('[data-row]') !== fromRow) score += 4000;
    if (zoneOf(el) !== fromZone) score += 2000;
    if (score < bestScore) {
      bestScore = score;
      best = el;
    }
  }
  if (!best) return false;
  // Crossing into another zone returns to where you were there.
  const z = zoneOf(best);
  if (z !== fromZone) {
    const remembered = memory.get(z);
    if (remembered && all.includes(remembered)) best = remembered;
    else if (z === 'rail') best = all.find((e) => zoneOf(e) === 'rail' && e.getAttribute('aria-current') === 'page') ?? best;
  }
  focus(best);
  return true;
}

export function press(b: Button, repeat = false) {
  html.dataset.input = 'pad';
  const top = layers[layers.length - 1];
  if (top?.onButton?.(b, repeat)) return;
  if (!top && viewHandler?.(b, repeat)) return;
  if (b === 'up' || b === 'down' || b === 'left' || b === 'right') {
    const el = focused();
    // Text fields keep left/right for the caret.
    if (el && (b === 'left' || b === 'right') && el.matches('input[type="text"], input[type="search"], input:not([type]), textarea') && !repeat) {
      const i = el as HTMLInputElement;
      const atEdge = b === 'left' ? i.selectionStart === 0 : i.selectionEnd === i.value.length;
      if (!atEdge) return;
    }
    move(b);
    return;
  }
  if (b === 'a') {
    const el = focused();
    if (el && !el.matches('input, textarea')) el.click();
    else el?.focus();
    return;
  }
  if (b === 'b' && top) {
    closeLayer();
    return;
  }
  globalHandler?.(b, repeat);
}

/** Modal layers (sheets, dialogs, the PLAY screen) trap navigation until closed. */
export function pushLayer(root: HTMLElement, onButton?: ButtonHandler, close?: () => void) {
  const layer: Layer & { close?: () => void } = { root, onButton, restore: focused(), close };
  layers.push(layer);
  document.getElementById('app')!.inert = true;
  requestAnimationFrame(() => {
    const first = root.querySelector<HTMLElement>('[data-autofocus]') ?? candidates(root)[0];
    if (first) focus(first, { instant: true });
  });
}

export function closeLayer() {
  const layer = layers[layers.length - 1] as (Layer & { close?: () => void }) | undefined;
  if (layer?.close) layer.close();
  else popLayer();
}

export function popLayer(root?: HTMLElement) {
  const idx = root ? layers.findIndex((l) => l.root === root) : layers.length - 1;
  if (idx < 0) return;
  const [layer] = layers.splice(idx, 1);
  if (!layers.length) document.getElementById('app')!.inert = false;
  if (layer.restore?.isConnected) focus(layer.restore, { scroll: false });
}

export function hasLayer() { return layers.length > 0; }

export function forget(zone: string) { memory.delete(zone); }

// ---------------------------------------------------------------- input sources

const KEYS: Record<string, Button> = {
  ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right',
  Enter: 'a', Escape: 'b', BrowserBack: 'b',
};

export function installInput() {
  window.addEventListener('keydown', (e) => {
    const t = e.target as HTMLElement;
    const typing = t.matches('input, textarea');
    let b: Button | undefined = KEYS[e.key];
    if (!b && !typing) {
      if (e.key === 'Backspace') b = 'b';
      else if (e.key === '/') b = 'x';
      else if (e.key === 'f') b = 'y';
      else if (e.key === 'q' || e.key === 'PageUp') b = 'lb';
      else if (e.key === 'e' || e.key === 'PageDown') b = 'rb';
      else if (e.key === 'm') b = 'start';
      else if (e.key === 'v') b = 'select';
    }
    if (!b) return;
    if (typing && b === 'a' && t.matches('textarea')) return;
    if (e.key === 'Enter' && t.matches('button, a') && e.repeat) return;
    e.preventDefault();
    press(b, e.repeat);
  });
  // Tab / screen-reader focus keeps the visual focus in sync.
  document.addEventListener('focusin', (e) => {
    const el = (e.target as HTMLElement).closest<HTMLElement>('[data-nav]');
    if (el && el !== current) focus(el, { scroll: html.dataset.input !== 'pointer' });
  });
  let lastX = -1;
  let lastY = -1;
  window.addEventListener('pointermove', (e) => {
    if (e.pointerType === 'touch') return;
    if (Math.abs(e.clientX - lastX) + Math.abs(e.clientY - lastY) > 3 && lastX >= 0) html.dataset.input = 'pointer';
    lastX = e.clientX;
    lastY = e.clientY;
  }, { passive: true });
  window.addEventListener('pointerdown', (e) => {
    html.dataset.input = e.pointerType === 'touch' ? 'touch' : 'pointer';
    const el = (e.target as HTMLElement).closest<HTMLElement>('[data-nav]');
    if (el) focus(el, { scroll: false });
  }, { passive: true });
}

/** Browser Gamepad API, used only outside the app (the app reads pads natively in Rust). */
export function pollGamepads(): () => void {
  const prev: Record<string, boolean> = {};
  const next: Record<string, number> = {};
  const map: [number, Button][] = [[12, 'up'], [13, 'down'], [14, 'left'], [15, 'right'], [0, 'a'], [1, 'b'], [2, 'x'], [3, 'y'], [4, 'lb'], [5, 'rb'], [9, 'start'], [8, 'select']];
  return () => {
    const pads = navigator.getGamepads?.() ?? [];
    const pad = [...pads].find(Boolean);
    if (!pad) return;
    const now = performance.now();
    const axes: [boolean, Button][] = [[pad.axes[1] < -0.55, 'up'], [pad.axes[1] > 0.55, 'down'], [pad.axes[0] < -0.55, 'left'], [pad.axes[0] > 0.55, 'right']];
    const states = new Map<Button, boolean>();
    for (const [i, b] of map) states.set(b, !!pad.buttons[i]?.pressed);
    for (const [on, b] of axes) if (on) states.set(b, true);
    for (const [b, on] of states) {
      if (on && !prev[b]) { press(b); next[b] = now + 340; }
      else if (on && ['up', 'down', 'left', 'right'].includes(b) && now > next[b]) { press(b, true); next[b] = now + 95; }
      prev[b] = on;
    }
  };
}
