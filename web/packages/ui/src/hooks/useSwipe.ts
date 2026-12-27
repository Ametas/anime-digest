import { type RefCallback, useCallback, useLayoutEffect, useRef } from 'react';
import { reducedMotion } from './useReducedMotion';
import { attachWheel } from './wheelSwipe';

/** Движение тачпадом навстречу жесту. */
export interface ReverseSwipe {
  /** Жест начался: самое время подгрузить то, что он откроет. */
  prepare?: () => void;
  go: () => void;
}

export interface SwipeOptions {
  /** `sideways` — в обе стороны: листание вкладок. */
  direction: 'right' | 'down' | 'up' | 'sideways';
  /** Палец отпущен достаточно далеко или быстро. У `sideways` — куда листаем: 1 вперёд (палец влево), -1 назад. */
  onSwipe: (step: 1 | -1) => void;
  /** `sideways`: есть ли что показать с этой стороны. Нет — жест не начинаем, и он достаётся тому, кто снаружи (шторке). */
  can?: (step: 1 | -1) => boolean;
  /** Сколько нужно протянуть, px; по умолчанию треть размера элемента. */
  distance?: number;
  /** Доля хода пальца, на которую сдвигается элемент: меньше единицы — тянется с сопротивлением. */
  pull?: number;
  /** Сработать, как только протянули достаточно, не дожидаясь отпускания. */
  eager?: boolean;
  /** Показать ход пальца по-своему, а не сдвигом элемента; `null` — вернуть как было. */
  follow?: (el: HTMLElement, shift: number | null) => void;
  /** Жест вбок — ещё и двумя пальцами по тачпаду. Возвращает область, над которой он работает (может быть шире самого элемента). */
  wheel?: (el: HTMLElement) => HTMLElement;
  /** У `right`: что делает тачпад в обратную сторону, справа налево. Элемент подаётся навстречу вполсилы; `null` — ничего. */
  reverse?: () => ReverseSwipe | null;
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
/** С какой силой элемент подаётся навстречу обратному жесту. */
const REVERSE_PULL = 0.5;
/** Здесь палец занят своим делом. */
const BUSY = 'input, textarea, select, video, iframe, [contenteditable]';

const SIGN = { right: 1, down: 1, up: -1, sideways: 0 } as const;

/** Диалог ловит тачпад над всем экраном, поэтому отзывается только верхний из открытых; закрывающийся — уже нет. Не диалог — всегда. */
function isTop(el: HTMLElement): boolean {
  return el.getAttribute('role') !== 'dialog' || Array.from(document.querySelectorAll('[role="dialog"][data-state="open"]')).at(-1) === el;
}

interface Pull { sign: 1 | -1; shift: number }
interface Drag extends Pull { id: number; x: number; y: number; active: boolean; speed: number; last: number; at: number }

/**
 * Жест пальцем (а с `wheel` и двумя пальцами по тачпаду): элемент идёт за ним, а отпущенный раньше времени пружинит обратно. Мышь не трогаем: ею выделяют текст. Чтобы браузер отдал движение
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
  const horizontal = () => ['right', 'sideways'].includes(read().direction);
  const size = () => (horizontal() ? el.offsetWidth : el.offsetHeight) || 1;
  const backdrop = () => (el.previousElementSibling instanceof HTMLElement && 'backdrop' in el.previousElementSibling.dataset ? el.previousElementSibling : null);
  const offset = (d: Pull) => d.shift * d.sign * (read().pull ?? 1);

  const place = (d: Pull) => {
    const { follow } = read();
    if (follow) follow(el, offset(d));
    else el.style.transform = horizontal() ? `translateX(${offset(d)}px)` : `translateY(${offset(d)}px)`;
    const behind = backdrop();
    if (behind) behind.style.opacity = String(1 - Math.min(1, d.shift / size()) * 0.8);
  };
  const settle = () => {
    const from = el.style.transform;
    el.style.transform = '';
    delete el.dataset.swiped;
    const behind = backdrop();
    if (behind) behind.style.opacity = '';
    read().follow?.(el, null);
    if (!from || reducedMotion() || typeof el.animate !== 'function') return;
    const easing = getComputedStyle(el).getPropertyValue('--spring').trim() || 'ease-out';
    el.animate([{ transform: from }, { transform: 'none' }], { duration: 450, easing });
  };
  /** Палец вправо — назад. */
  const stepOf = (sign: 1 | -1) => (sign === 1 ? -1 : 1);
  const finish = (d: Drag) => {
    const { distance = size() / 3 } = read();
    if (d.shift < distance && !(d.speed > FLICK && d.shift > FLICK_MIN)) return settle();
    commit(d);
  };
  /** Жест состоялся. */
  const commit = (d: Pull) => {
    const { onSwipe, direction } = read();
    const step = stepOf(d.sign);
    if (direction === 'sideways') { el.style.transform = ''; onSwipe(step); return; } // новое содержимое въезжает само (`useSlideIn`)
    const dialog = el.dataset.state === 'open';
    if (dialog) {
      el.dataset.swiped = '';
      el.style.setProperty('--swipe', `${offset(d)}px`);
    }
    onSwipe(step);
    if (!dialog) return settle();
    timer = window.setTimeout(() => { if (el.dataset.state === 'open') settle(); }, CLOSE_WAIT_MS);
  };

  const down = (e: PointerEvent) => {
    if (e.pointerType !== 'touch' || !e.isPrimary || (e.target instanceof Element && e.target.closest(BUSY)) || read().when?.() === false) return;
    drag = { id: e.pointerId, x: e.clientX, y: e.clientY, sign: 1, active: false, shift: 0, speed: 0, last: 0, at: e.timeStamp };
  };
  const move = (e: PointerEvent) => {
    if (!drag || e.pointerId !== drag.id) return;
    const dx = e.clientX - drag.x;
    const dy = e.clientY - drag.y;
    const main = horizontal() ? dx : dy;
    if (!drag.active) drag.sign = (SIGN[read().direction] || Math.sign(main) || 1) as 1 | -1;
    const along = main * drag.sign;
    const across = Math.abs(horizontal() ? dy : dx);
    if (!drag.active) {
      if (across > SLOP || along < -SLOP) drag = null;
      if (!drag || along <= SLOP || along <= across) return;
      if (read().direction === 'sideways' && read().can?.(stepOf(drag.sign)) === false) { drag = null; return; }
      drag.active = true;
      el.setPointerCapture?.(e.pointerId);
    }
    // жест наш: шторке, внутри которой мы лежим, его не отдаём
    e.stopPropagation();
    drag.shift = Math.max(0, along - SLOP);
    const passed = e.timeStamp - drag.at;
    if (passed > 0) drag.speed = drag.speed * 0.4 + ((drag.shift - drag.last) / passed) * 0.6;
    drag.last = drag.shift;
    drag.at = e.timeStamp;
    const { eager, distance = size() / 3 } = read();
    if (eager && drag.shift >= distance) {
      const done = drag;
      drag = null;
      finish(done);
      return;
    }
    place(drag);
  };
  const up = (e: PointerEvent) => {
    const done = drag;
    if (!done || e.pointerId !== done.id) return;
    drag = null;
    if (!done.active) return;
    e.stopPropagation();
    if (e.type === 'pointercancel') settle();
    else finish(done);
  };

  const events = [['pointerdown', down], ['pointermove', move], ['pointerup', up], ['pointercancel', up]] as const;
  events.forEach(([name, listener]) => el.addEventListener(name, listener));
  const against = (sign: 1 | -1) => (SIGN[read().direction] || sign) !== sign;
  const area = horizontal() ? read().wheel?.(el) : undefined;
  const unwheel = area && attachWheel(area, {
    start: (sign) => {
      if (!isTop(el) || read().when?.() === false) return false;
      if (against(sign)) {
        const reverse = read().reverse?.();
        reverse?.prepare?.();
        return Boolean(reverse);
      }
      return read().can?.(stepOf(sign)) !== false;
    },
    move: (shift, sign) => {
      if (against(sign)) el.style.transform = `translateX(${-shift * REVERSE_PULL}px)`;
      else place({ sign, shift });
    },
    end: (done, sign, shift) => {
      if (!done) settle();
      else if (against(sign)) {
        read().reverse?.()?.go();
        timer = window.setTimeout(settle, CLOSE_WAIT_MS);
      } else commit({ sign, shift });
    },
  });
  return () => {
    window.clearTimeout(timer);
    unwheel?.();
    events.forEach(([name, listener]) => el.removeEventListener(name, listener));
  };
}
