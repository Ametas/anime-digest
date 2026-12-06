import { reducedMotion } from '@anime-hub/ui';
import { useCallback, useRef, useState } from 'react';

/** Поле у края окна, которое оставляем при выравнивании. */
const MARGIN = 24;
/** Сколько ждём конца плавной прокрутки, если браузер не шлёт `scrollend`. */
const SETTLE_MS = 500;

const behavior = (): ScrollBehavior => (reducedMotion() ? 'auto' : 'smooth');

/** Длительность прокрутки при открытии — как у раскрытия блока (`--dur-slow`), чтобы они шли вместе. */
function scrollMs(): number {
  const raw = getComputedStyle(document.documentElement).getPropertyValue('--dur-slow').trim();
  const ms = raw.endsWith('ms') ? parseFloat(raw) : raw.endsWith('s') ? parseFloat(raw) * 1000 : Number.NaN;
  return Number.isFinite(ms) && ms > 0 ? ms : 450;
}

const easeOut = (t: number) => 1 - (1 - t) ** 3;

/**
 * Плавно ведёт окно к `top` за `ms`, кадр за кадром. Свою прокрутку, а не `behavior: 'smooth'`, берём потому, что документ ещё растёт
 * (блок раскрывается): родная плавная прокрутка обрезает цель по высоте на момент старта. Любое действие пользователя её прерывает.
 * Возвращает отмену.
 */
function tweenScroll(top: number, ms: number): () => void {
  if (reducedMotion()) { window.scrollTo({ top, behavior: 'auto' }); return () => {}; }
  const from = window.scrollY;
  const start = performance.now();
  let frame = 0;
  const stop = () => {
    cancelAnimationFrame(frame);
    for (const type of ['wheel', 'touchstart', 'keydown', 'pointerdown']) window.removeEventListener(type, stop);
  };
  const step = (now: number) => {
    const t = Math.min(1, (now - start) / ms);
    window.scrollTo({ top: from + (top - from) * easeOut(t), behavior: 'instant' });
    if (t < 1) frame = requestAnimationFrame(step); else stop();
  };
  for (const type of ['wheel', 'touchstart', 'keydown', 'pointerdown']) window.addEventListener(type, stop, { passive: true, once: true });
  frame = requestAnimationFrame(step);
  return stop;
}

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
 * Открытие: окно сдвигается сразу, одновременно с раскрытием блока: цель считается по его конечной высоте (`onOpening`), так чтобы ряд и блок
 * были видны (не помещаются — ряд к верху). Когда блок раскрылся, положение проверяется ещё раз (`onOpened`): содержимое могло догрузиться.
 * Закрытие: если после выравнивания окно не трогали, оно сначала плавно возвращается, где было, и только потом блок сворачивается:
 * так страница не дёргается, когда документ становится короче.
 */
export function useFranchisePanel() {
  // `open: false` — блок ещё в дереве и сворачивается; после анимации он убирается (`onExited`)
  const [panel, setPanel] = useState<{ id: number; open: boolean } | null>(null);
  const panelEl = useRef<HTMLLIElement | null>(null);
  const trail = useRef<{ from: number; to: number } | null>(null);
  const busy = useRef(false);
  const cancelScroll = useRef<() => void>(() => {});

  /** `grow` — на сколько блок ещё вырастет до конечной высоты (в начале раскрытия), 0 — когда он уже раскрыт. */
  const align = useCallback((grow: number) => {
    const el = panelEl.current;
    const row = el?.previousElementSibling;
    if (!el || !row) return;
    const rowTop = row.getBoundingClientRect().top;
    const panelBottom = el.getBoundingClientRect().bottom + grow;
    const room = window.innerHeight - 2 * MARGIN;
    let dy: number;
    if (panelBottom - rowTop <= room) dy = panelBottom > window.innerHeight - MARGIN ? panelBottom - window.innerHeight + MARGIN : Math.min(0, rowTop - MARGIN);
    else dy = rowTop - MARGIN;
    if (trail.current) trail.current.to = window.scrollY + dy;
    if (Math.abs(dy) > 2) {
      cancelScroll.current();
      cancelScroll.current = tweenScroll(window.scrollY + dy, scrollMs());
    }
  }, []);

  /** Раскрытие началось: высота содержимого уже известна, а блок ещё свёрнут. */
  const onOpening = useCallback(() => {
    const reveal = panelEl.current?.firstElementChild;
    const inner = reveal?.firstElementChild;
    align(reveal && inner ? Math.max(0, inner.scrollHeight - reveal.getBoundingClientRect().height) : 0);
  }, [align]);

  const close = async () => {
    if (busy.current) return;
    busy.current = true;
    cancelScroll.current();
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
    onOpening,
    onOpened: () => align(0),
    onExited: () => setPanel((p) => (p && !p.open ? null : p)),
  };
}
