import './styles.css';
import gsap from 'gsap';
import { initApi, isTauri } from './api';
import { errorText, toast } from './components';
import { h } from './dom';
import { installInput, pollGamepads, press, setGlobalHandler, hasLayer } from './nav';
import { back, currentRoute, navigate, onRoute, register, reload } from './router';
import { store, changed, onChange } from './store';
import { applyTheme, refreshHints, refreshRail, SECTION_ORDER } from './shell';
import { gameExited, gameStarted } from './play';
import { installDrop } from './importer';
import { renderHome } from './views/home';
import { renderLibrary } from './views/library';
import { renderConsoles } from './views/consoles';
import { renderGame, replaceCards } from './views/game';
import { renderSettings } from './views/settings';

async function start() {
  const api = await initApi();
  const boot = await api.bootstrap();
  store.boot = boot;
  store.settings = boot.settings;
  store.retroarch = boot.retroarch;
  store.ra = boot.achievements;
  boot.consoles.forEach((c) => store.consoles.set(c.id, c));
  store.games = await api.listGames();
  applyTheme();

  register('home', renderHome);
  register('library', renderLibrary);
  register('favorites', renderLibrary);
  register('recent', renderLibrary);
  register('consoles', renderConsoles);
  register('game', renderGame);
  register('settings', renderSettings);
  onRoute(() => { refreshRail(); refreshHints(); });

  installInput();
  setGlobalHandler((b) => {
    if (b === 'b') { back(); return true; }
    if (b === 'lb' || b === 'rb') {
      const cur = currentRoute()?.name ?? 'home';
      const i = Math.max(0, SECTION_ORDER.indexOf(cur as never));
      const next = SECTION_ORDER[(i + (b === 'rb' ? 1 : SECTION_ORDER.length - 1)) % SECTION_ORDER.length];
      navigate({ name: next });
      return true;
    }
    return false;
  });

  // One clock for everything that ticks: browser gamepads (outside the app) and GSAP.
  if (!isTauri) gsap.ticker.add(pollGamepads());
  // Idle motion is for when you're looking around, not for a Deck left on the menu: after
  // 12 s without input every loop pauses (CSS and GSAP), so the screen stops repainting and the
  // CPU/GPU go quiet. The next button press, touch or mouse move brings it back.
  const root = document.documentElement;
  let idleTimer = 0;
  const wake = () => {
    if (root.classList.contains('is-idle')) {
      root.classList.remove('is-idle');
      gsap.globalTimeline.resume();
    }
    clearTimeout(idleTimer);
    idleTimer = window.setTimeout(() => {
      root.classList.add('is-idle');
      gsap.globalTimeline.pause();
    }, 12000);
  };
  for (const ev of ['keydown', 'pointerdown', 'pointermove', 'wheel', 'touchstart']) window.addEventListener(ev, wake, { passive: true });
  wake();
  // CSS loops pause while hidden; GSAP already sleeps with requestAnimationFrame.
  document.addEventListener('visibilitychange', () => {
    document.documentElement.classList.toggle('is-hidden', document.hidden);
  });

  // Rust → UI events.
  if (isTauri) await api.on<{ button: Parameters<typeof press>[0]; repeat: boolean }>('pad', (p) => { wake(); press(p.button, p.repeat); });
  await api.on('game-started', gameStarted);
  await api.on('game-exited', gameExited);
  let refreshTimer = 0;
  // Background metadata arrives one game at a time. Batch it, then swap only those cards in
  // place: the page keeps its scroll position and controller focus.
  const updated = new Set<number>();
  await api.on<number>('game-updated', (id) => {
    updated.add(id);
    clearTimeout(refreshTimer);
    refreshTimer = window.setTimeout(async () => {
      const ids = [...updated];
      updated.clear();
      try {
        store.games = await api.listGames();
      } catch (e) {
        console.warn('library refresh failed', e);
        return;
      }
      changed();
      for (const id of ids) {
        const g = store.games.find((x) => x.id === id);
        if (g) replaceCards(g);
      }
      // A game page shows the game that changed: re-render it, unless something is open on top.
      const r = currentRoute();
      if (r?.name === 'game' && ids.includes(Number(r.params?.id)) && !hasLayer() && store.running === null) reload();
    }, 900);
  });
  onChange(() => { refreshRail(); });
  await installDrop();

  await navigate({ name: 'home' });

  if (boot.notice) toast(boot.notice, 'error', 12000);
  if (boot.recoveredImports) toast(`${boot.recoveredImports} interrupted ${boot.recoveredImports === 1 ? 'copy was' : 'copies were'} cleaned up. Add those files again to finish.`);
  if (store.settings.scanOnLaunch && !boot.firstRun && isTauri) {
    api.scanLibrary().then(async (r) => {
      const n = r.added.length;
      if (!n) return;
      store.games = await api.listGames();
      changed();
      if (!hasLayer()) reload();
      toast(`Found ${n} new ${n === 1 ? 'game' : 'games'}`);
    }).catch((e) => toast(errorText(e), 'error'));
  }
}

start().catch((e) => {
  document.getElementById('main')!.replaceChildren(h('div', { class: 'view' },
    h('h1', { class: 'page-title' }, 'retroGG couldn’t start'),
    h('p', { class: 'page-sub', style: 'max-width:60ch;white-space:pre-line' }, errorText(e))));
  console.error(e);
});
