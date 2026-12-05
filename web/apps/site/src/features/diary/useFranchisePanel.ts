import { reducedMotion } from '@anime-hub/ui';
import { useCallback, useRef, useState } from 'react';

/** Поле у края окна, которое оставляем при выравнивании. */
const MARGIN = 24;
/** Сколько ждём конца плавной прокрутки, если браузер не шлёт `scrollend`. */
const SETTLE_MS = 500;

const behavior = (): ScrollBehavior => (reducedMotion() ? 'auto' : 'smooth');

/** Ждёт, пока плавная прокрутка закончится (событие `scrollend`, а если его нет — по таймеру). */
function settled(): Promise<void> {
  if (reducedMotion()) return Promise.resolve();
  return new Promise((resolve) => {
    const done = () => { window.removeEventListener('scrollend', done); clearTimeout(timer); resolve(); };
    const timer = setTimeout(done, SETTLE_MS);
    window.addEventListener('scrollend', done, { once: true });
  });
}

/**
 * Состояние выезжающего блока франшизы и его прокрутка.
 * Открытие: блок сначала раскрывается по высоте, потом окно плавно сдвигается так, чтобы ряд и блок были видны (не помещаются — ряд к верху).
 * Закрытие: если после выравнивания окно не трогали, оно сначала плавно возвращается, где было, и только потом блок сворачивается:
 * так страница не дёргается, когда документ становится короче.
 */
export function useFranchisePanel() {
  // `open: false` — блок ещё в дереве и сворачивается; после анимации он убирается (`onExited`)
  const [panel, setPanel] = useState<{ id: number; open: boolean } | null>(null);
  const panelEl = useRef<HTMLLIElement | null>(null);
  const trail = useRef<{ from: number; to: number } | null>(null);
  const busy = useRef(false);

  const align = useCallback(() => {
    const el = panelEl.current;
    const row = el?.previousElementSibling;
    if (!el || !row) return;
    const rowTop = row.getBoundingClientRect().top;
    const panelBottom = el.getBoundingClientRect().bottom;
    const room = window.innerHeight - 2 * MARGIN;
    let dy: number;
    if (panelBottom - rowTop <= room) dy = panelBottom > window.innerHeight - MARGIN ? panelBottom - window.innerHeight + MARGIN : Math.min(0, rowTop - MARGIN);
    else dy = rowTop - MARGIN;
    if (trail.current) trail.current.to = window.scrollY + dy;
    if (Math.abs(dy) > 2) window.scrollBy({ top: dy, behavior: behavior() });
  }, []);

  const close = async () => {
    if (busy.current) return;
    busy.current = true;
    const t = trail.current;
    // окно трогали вручную — не тащим его назад
    if (t && Math.abs(window.scrollY - t.to) <= 60 && Math.abs(t.to - t.from) > 2) {
      window.scrollTo({ top: t.from, behavior: behavior() });
      await settled();
    }
    trail.current = null;
    busy.current = false;
    setPanel((p) => (p ? { ...p, open: false } : p));
  };

  const toggle = (id: number) => {
    if (panel?.open && panel.id === id) { void close(); return; }
    if (!panel) trail.current = { from: window.scrollY, to: window.scrollY };
    setPanel({ id, open: true });
  };

  return {
    shown: panel?.id ?? null,
    selected: panel?.open ? panel.id : null,
    open: panel?.open ?? false,
    toggle,
    panelRef: (el: HTMLLIElement | null) => { panelEl.current = el; },
    onOpened: align,
    onExited: () => setPanel((p) => (p && !p.open ? null : p)),
  };
}
