import { useEffect } from 'react';
import { onAwake } from './awake';

/** Сколько кадров в секунду у декора (снег, гирлянда, шары): каждый его кадр заставляет видеокарту собрать экран заново. */
export const DECOR_FPS = 30;
const INTERVAL = 1000 / DECOR_FPS;
/** После паузы декор продолжает с того же места, а не прыгает на всё пропущенное время, мс. */
const MAX_STEP = 100;

/** Рисует кадр: `dt` — сколько прошло с прошлого, мс (после паузы не больше 0,1 с). */
type Draw = (ts: number, dt: number) => void;

const draws = new Set<Draw>();
let holds = 0;
let awake = true;
let stopWatching: (() => void) | null = null;
let raf = 0;
let timer = 0;
let last = 0;
let next = 0;

function tick(ts: number) {
  if (ts + 0.5 < next) { raf = requestAnimationFrame(tick); return; }
  next = ts - next >= INTERVAL ? ts + INTERVAL : next + INTERVAL;
  const dt = Math.max(0, Math.min(MAX_STEP, ts - last));
  last = ts;
  draws.forEach((draw) => draw(ts, dt));
  // до следующего кадра ждём таймером: пустые requestAnimationFrame будили бы страницу 60–165 раз в секунду
  timer = window.setTimeout(() => { raf = requestAnimationFrame(tick); }, INTERVAL - 8);
}

function sync() {
  window.clearTimeout(timer);
  cancelAnimationFrame(raf);
  if (!awake || holds > 0 || draws.size === 0) return;
  last = performance.now();
  next = last;
  raf = requestAnimationFrame(tick);
}

/** Подписывает на общий кадр декора. Один счётчик на всех: снег и гирлянда меняются в одном кадре, а не в двух соседних. */
export function onDecorFrame(draw: Draw): () => void {
  if (draws.size === 0) {
    awake = !document.hidden;
    stopWatching = onAwake((now) => { awake = now; sync(); });
  }
  draws.add(draw);
  sync();
  return () => {
    draws.delete(draw);
    if (draws.size === 0) { stopWatching?.(); stopWatching = null; }
    sync();
  };
}

/** Пока `active`, декор стоит: поверх страницы открыта шторка, и двигать фон под ней незачем. */
export function useDecorHold(active: boolean): void {
  useEffect(() => {
    if (!active) return;
    holds += 1;
    sync();
    return () => { holds -= 1; sync(); };
  }, [active]);
}

/**
 * Двигает бесконечные CSS-анимации элементов с `data-ambient`. Сами по себе они стоят (`animation-play-state: paused` в base.css), иначе шли бы с частотой
 * экрана; кривые и длительность остаются в CSS, отсюда приходит только время.
 */
export function useAmbient(): void {
  useEffect(() => onDecorFrame((_, dt) => {
    document.querySelectorAll('[data-ambient]').forEach((el) => {
      // в jsdom и старых браузерах метода нет: декор просто стоит
      el.getAnimations?.().forEach((a) => { if ('animationName' in a) a.currentTime = Number(a.currentTime ?? 0) + dt; });
    });
  }), []);
}
