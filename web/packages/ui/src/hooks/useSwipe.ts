import { type RefCallback, useCallback, useLayoutEffect, useRef } from 'react';
import { reducedMotion } from './useReducedMotion';

export interface SwipeOptions {
  direction: 'right' | 'down' | 'up';
  /** Палец отпущен достаточно далеко или быстро. */
  onSwipe: () => void;
  /** Сколько нужно протянуть, px; по умолчанию треть размера элемента. */
  distance?: number;
  /** Доля хода пальца, на которую сдвигается элемент: меньше единицы — тянется с сопротивлением. */
  pull?: number;
  /** Можно ли начать жест сейчас. */
  when?: () => boolean;
}

/** Дальше этого палец уже ведут, а не нажимают. */
const SLOP = 10;
/** Скорость броска, px/мс: при ней хватает и короткого движения. */
const FLICK = 0.5;
const FLICK_MIN = 24;
/** Сколько ждём, что шторка начнёт закрываться; не начала (закрытие отменили) — возвращаем её на место. */
const CLOSE_WAIT_MS = 250;
/** Здесь палец занят своим делом. */
const BUSY = 'input, textarea, select, video, iframe, [contenteditable]';

const SIGN = { right: 1, down: 1, up: -1 } as const;

interface Drag { id: number; x: number; y: number; active: boolean; shift: number; speed: number; last: number; at: number }

/**
 * Жест пальцем: элемент идёт за ним, а отпущенный раньше времени пружинит обратно. Мышь не трогаем: ею выделяют текст. Чтобы браузер отдал движение
 * нам, у элемента и его прокручиваемой области должен стоять `touch-action` без этого направления; вложенные карусели прокручиваются как обычно.
 *
 * У диалога (`data-state`) сдвиг в момент броска остаётся в `--swipe`, и с него начинается анимация закрытия (`[data-swiped]`). Подложка перед ним
 * (`data-backdrop`) светлеет вместе с ходом пальца.
 */
export function useSwipe(options: SwipeOptions): RefCallback<HTMLElement> {
  const latest = useRef(options);
  useLayoutEffect(() => { latest.current = options; });
  return useCallback((el: HTMLElement | null) => (el ? attach(el, () => latest.current) : undefined), []);
}

function attach(el: HTMLElement, read: () => SwipeOptions): () => void {
  let drag: Drag | null = null;
  let timer = 0;
  const horizontal = () => read().direction === 'right';
  const size = () => (horizontal() ? el.offsetWidth : el.offsetHeight) || 1;
  const backdrop = () => (el.previousElementSibling instanceof HTMLElement && 'backdrop' in el.previousElementSibling.dataset ? el.previousElementSibling : null);
  const offset = (d: Drag) => d.shift * SIGN[read().direction] * (read().pull ?? 1);

  const place = (d: Drag) => {
    el.style.transform = horizontal() ? `translateX(${offset(d)}px)` : `translateY(${offset(d)}px)`;
    const behind = backdrop();
    if (behind) behind.style.opacity = String(1 - Math.min(1, d.shift / size()) * 0.8);
  };
  const settle = () => {
    const from = el.style.transform;
    el.style.transform = '';
    delete el.dataset.swiped;
    const behind = backdrop();
    if (behind) behind.style.opacity = '';
    if (!from || reducedMotion() || typeof el.animate !== 'function') return;
    const easing = getComputedStyle(el).getPropertyValue('--spring').trim() || 'ease-out';
    el.animate([{ transform: from }, { transform: 'none' }], { duration: 450, easing });
  };
  const finish = (d: Drag) => {
    const { onSwipe, distance = size() / 3 } = read();
    if (d.shift < distance && !(d.speed > FLICK && d.shift > FLICK_MIN)) return settle();
    const dialog = el.dataset.state === 'open';
    if (dialog) {
      el.dataset.swiped = '';
      el.style.setProperty('--swipe', `${offset(d)}px`);
    }
    onSwipe();
    if (!dialog) return settle();
    timer = window.setTimeout(() => { if (el.dataset.state === 'open') settle(); }, CLOSE_WAIT_MS);
  };

  const down = (e: PointerEvent) => {
    if (e.pointerType !== 'touch' || !e.isPrimary || (e.target instanceof Element && e.target.closest(BUSY)) || read().when?.() === false) return;
    drag = { id: e.pointerId, x: e.clientX, y: e.clientY, active: false, shift: 0, speed: 0, last: 0, at: e.timeStamp };
  };
  const move = (e: PointerEvent) => {
    if (!drag || e.pointerId !== drag.id) return;
    const dx = e.clientX - drag.x;
    const dy = e.clientY - drag.y;
    const along = (horizontal() ? dx : dy) * SIGN[read().direction];
    const across = Math.abs(horizontal() ? dy : dx);
    if (!drag.active) {
      if (across > SLOP || along < -SLOP) drag = null;
      if (!drag || along <= SLOP || along <= across) return;
      drag.active = true;
      el.setPointerCapture?.(e.pointerId);
    }
    drag.shift = Math.max(0, along - SLOP);
    const passed = e.timeStamp - drag.at;
    if (passed > 0) drag.speed = drag.speed * 0.4 + ((drag.shift - drag.last) / passed) * 0.6;
    drag.last = drag.shift;
    drag.at = e.timeStamp;
    place(drag);
  };
  const up = (e: PointerEvent) => {
    const done = drag;
    if (!done || e.pointerId !== done.id) return;
    drag = null;
    if (!done.active) return;
    if (e.type === 'pointercancel') settle();
    else finish(done);
  };

  const events = [['pointerdown', down], ['pointermove', move], ['pointerup', up], ['pointercancel', up]] as const;
  events.forEach(([name, listener]) => el.addEventListener(name, listener));
  return () => {
    window.clearTimeout(timer);
    events.forEach(([name, listener]) => el.removeEventListener(name, listener));
  };
}
