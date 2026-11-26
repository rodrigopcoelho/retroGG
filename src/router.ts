// View stack with continuous transitions. Rail sections are top-level (switching resets the
// stack); a game page is pushed on top so B returns to exactly where you were.

import gsap from 'gsap';
import { h } from './dom';
import { focus, forget, setViewHandler, candidates, type ButtonHandler, type Button } from './nav';
import { reduced, seatEase } from './components';

export type RouteName = 'home' | 'library' | 'consoles' | 'favorites' | 'recent' | 'game' | 'settings';
export interface Route { name: RouteName; params?: Record<string, string | number | undefined> }

export interface Hint { b: Button; label: string; run?: () => void }

export interface View {
  el: HTMLElement;
  title: string;
  hints?: Hint[];
  ctx?: string;
  onButton?: ButtonHandler;
  initialFocus?: () => HTMLElement | null;
  refresh?: () => void;
  destroy?: () => void;
  /** For the shared-element transition into a game page. */
  hero?: () => HTMLElement | null;
}

type Renderer = (route: Route) => Promise<View> | View;

interface Entry { route: Route; scroll: number; focusKey: string | null }

const renderers = new Map<RouteName, Renderer>();
const stack: Entry[] = [];
let currentView: View | null = null;
let onRouteChange: (r: Route, v: View) => void = () => {};
let busy = false;

export const TOP_LEVEL: RouteName[] = ['home', 'library', 'consoles', 'favorites', 'recent', 'settings'];

export function register(name: RouteName, r: Renderer) { renderers.set(name, r); }
export function onRoute(fn: (r: Route, v: View) => void) { onRouteChange = fn; }
export function currentRoute(): Route | null { return stack[stack.length - 1]?.route ?? null; }
export function view(): View | null { return currentView; }
export function canGoBack() { return stack.length > 1 || currentRoute()?.name !== 'home'; }

function stage() { return document.getElementById('main')!; }

function keyOf(el: Element | null): string | null {
  if (!el) return null;
  const g = el.closest<HTMLElement>('[data-game]');
  if (g) return `[data-game="${g.dataset.game}"]`;
  const k = el.closest<HTMLElement>('[data-key]');
  return k ? `[data-key="${k.dataset.key}"]` : null;
}

export async function navigate(route: Route, opts: { replace?: boolean; from?: HTMLElement | null } = {}) {
  if (busy) return;
  const top = stack[stack.length - 1];
  if (top) {
    top.scroll = stage().scrollTop;
    top.focusKey = keyOf(document.querySelector('#main .is-focus'));
  }
  if (TOP_LEVEL.includes(route.name)) stack.length = 0;
  else if (opts.replace) stack.pop();
  stack.push({ route, scroll: 0, focusKey: null });
  await show(route, { dir: 1, from: opts.from ?? null });
}

export async function back(): Promise<boolean> {
  if (busy) return true;
  if (stack.length > 1) {
    stack.pop();
    const e = stack[stack.length - 1];
    await show(e.route, { dir: -1, scroll: e.scroll, focusKey: e.focusKey });
    return true;
  }
  if (currentRoute()?.name !== 'home') {
    await navigate({ name: 'home' });
    return true;
  }
  return false;
}

/** Re-render the current view in place (after edits), keeping scroll and focus. */
export async function reload() {
  const e = stack[stack.length - 1];
  if (!e) return;
  e.scroll = stage().scrollTop;
  e.focusKey = keyOf(document.querySelector('#main .is-focus'));
  await show(e.route, { dir: 0, scroll: e.scroll, focusKey: e.focusKey });
}

async function show(route: Route, o: { dir: -1 | 0 | 1; from?: HTMLElement | null; scroll?: number; focusKey?: string | null }) {
  busy = true;
  try {
    const r = renderers.get(route.name)!;
    const next = await r(route);
    const old = currentView;
    const main = stage();
    const fromRect = o.from?.getBoundingClientRect() ?? null;
    const reduce = reduced();
    old?.destroy?.();

    const oldEl = old?.el;
    next.el.classList.add('view');
    next.el.setAttribute('aria-label', next.title);
    main.querySelector('.boot')?.remove();
    if (oldEl && !reduce && o.dir !== 0) {
      // Outgoing view keeps its place while the new one seats on top.
      const st = main.scrollTop;
      oldEl.style.cssText = `position:absolute;left:0;right:0;top:${-st}px;pointer-events:none`;
      gsap.to(oldEl, { opacity: 0, x: -28 * o.dir, duration: 0.2, ease: 'power2.in', onComplete: () => oldEl.remove() });
    } else {
      oldEl?.remove();
    }
    main.prepend(next.el);
    currentView = next;
    document.title = `${next.title} · retroGG`;
    main.scrollTop = o.scroll ?? 0;
    setViewHandler(next.onButton ?? null);
    forget('main');
    onRouteChange(route, next);

    if (!reduce && o.dir !== 0) {
      const heroEl = next.hero?.();
      if (fromRect && heroEl) {
        // Shared element: the cover you pressed becomes the game page's cover.
        const to = heroEl.getBoundingClientRect();
        gsap.fromTo(heroEl,
          { x: fromRect.left - to.left, y: fromRect.top - to.top, scaleX: fromRect.width / to.width, scaleY: fromRect.height / to.height, transformOrigin: '0 0' },
          { x: 0, y: 0, scaleX: 1, scaleY: 1, duration: 0.62, ease: seatEase, clearProps: 'transform' });
        const rest = [...next.el.children].flatMap((c) => (c.contains(heroEl) ? [...c.children].filter((x) => !x.contains(heroEl)) : [c]));
        gsap.from(rest, { opacity: 0, x: 26, duration: 0.5, ease: seatEase, delay: 0.08, stagger: 0.04, clearProps: 'all' });
      } else {
        gsap.from(next.el, { opacity: 0, x: 28 * o.dir, duration: 0.5, delay: 0.08, ease: seatEase, clearProps: 'opacity,transform' });
      }
    }

    const target = (o.focusKey && next.el.querySelector<HTMLElement>(o.focusKey)) || next.initialFocus?.() || candidates(next.el)[0] || null;
    if (target) focus(target, { scroll: !o.scroll, instant: true });
    else main.focus({ preventScroll: true });
  } finally {
    busy = false;
  }
}

export function placeholder(title: string, text: string): View {
  return { el: h('section', null, h('h1', { class: 'page-title' }, title), h('p', { class: 'page-sub' }, text)), title };
}
