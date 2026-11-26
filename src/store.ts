// App state shared by every view.

import type { Boot, ConsoleDef, Game, RaStatus, RetroArchStatus, Settings } from './types';

export const store = {
  boot: null as unknown as Boot,
  settings: null as unknown as Settings,
  games: [] as Game[],
  consoles: new Map<string, ConsoleDef>(),
  ra: null as unknown as RaStatus,
  retroarch: null as unknown as RetroArchStatus,
  running: null as number | null,
};

type Listener = () => void;
const listeners = new Set<Listener>();

export function onChange(fn: Listener) {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

export function changed() {
  listeners.forEach((fn) => fn());
}

export function consoleOf(g: Game): ConsoleDef | undefined {
  return store.consoles.get(g.consoleId);
}

export function gameById(id: number): Game | undefined {
  return store.games.find((g) => g.id === id);
}

export function upsertGame(g: Game) {
  const i = store.games.findIndex((x) => x.id === g.id);
  if (i >= 0) store.games[i] = g;
  else store.games.push(g);
}

export const FAMILIES = ['Nintendo', 'Sega', 'Sony', 'Other'] as const;
export const FAMILY_LABEL: Record<string, string> = { Nintendo: 'Nintendo', Sega: 'Sega', Sony: 'PlayStation', Other: 'Other systems' };

export function byTitle(a: Game, b: Game) {
  return sortKey(a.title).localeCompare(sortKey(b.title));
}

function sortKey(t: string) {
  return t.toLowerCase().replace(/^(the|a|an) /, '');
}
