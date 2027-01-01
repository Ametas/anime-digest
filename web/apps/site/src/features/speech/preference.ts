import { useSyncExternalStore } from 'react';

const key = 'neksa.speech.mode';
const revision = 'neksa.speech.revision';
export type Mode = 'server' | 'device' | 'warm';

export function mode(): Mode {
  try {
    const value = localStorage.getItem(key);
    if (value === 'warm' || value === 'device') return value;
    return 'server';
  } catch { return 'device'; }
}

const listeners = new Set<() => void>();
function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}
export const useMode = () => useSyncExternalStore(subscribe, mode);

let version = 0;
export const useRevision = () => useSyncExternalStore(subscribe, () => version);
export const changes = new EventTarget();

function notify() {
  version++;
  changes.dispatchEvent(new Event('change'));
  for (const listener of listeners) listener();
}

export function selectMode(next: Mode) {
  localStorage.setItem(key, next);
  notify();
}

export function invalidateModel() {
  localStorage.setItem(revision, crypto.randomUUID());
  notify();
}

window.addEventListener('storage', (event) => {
  if (event.key === null || event.key === key || event.key === revision) notify();
});
