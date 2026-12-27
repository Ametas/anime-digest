/** Сколько протянуть двумя пальцами по тачпаду, px прокрутки. */
const DISTANCE = 90;
/** Столько событий нет — пальцы убрали и инерция кончилась. */
const QUIET_MS = 130;
/** Раньше этого после срабатывания всё ещё идёт тот же свайп. */
const SAME_MS = 250;
/** Строка прокрутки в px: Firefox с мышью отдаёт движение строками. */
const LINE = 16;

/** Куда едет содержимое: 1 — вправо, -1 — влево. */
type Sign = 1 | -1;

export interface WheelSwipeHandlers {
  /** Можно ли начать жест в эту сторону. `false` — движение достаётся тому, кто снаружи, или браузеру. */
  start: (sign: Sign) => boolean;
  /** Протянули столько, но ещё не до конца. */
  move: (shift: number, sign: Sign) => void;
  /** `true` — дотянули, `false` — передумали или убрали пальцы раньше. */
  end: (done: boolean, sign: Sign, shift: number) => void;
}

/** Движение вбок в px; `null` — прокрутка вниз или щипок (масштаб приходит с ctrlKey). */
function sideways(e: WheelEvent): { step: number; sign: Sign } | null {
  if (e.ctrlKey || Math.abs(e.deltaX) <= Math.abs(e.deltaY)) return null;
  const unit = e.deltaMode === 1 ? LINE : e.deltaMode === 2 ? window.innerWidth : 1;
  return { step: Math.abs(e.deltaX) * unit, sign: e.deltaX > 0 ? -1 : 1 };
}

/** Под курсором своя прокрутка вбок (карусель, таблица): движение её. */
function scrollsItself(target: EventTarget | null, area: HTMLElement): boolean {
  for (let el = target instanceof Element ? target : null; el && el !== area; el = el.parentElement) {
    if (el.scrollWidth > el.clientWidth && /auto|scroll/.test(getComputedStyle(el).overflowX)) return true;
  }
  return false;
}

let stopCoasting: (() => void) | null = null;

/**
 * Жест сработал, но тачпад ещё около секунды шлёт затухающую инерцию. Глотаем её на всём окне, где бы ни был курсор: шторка уже закрылась, и остаток
 * свайпа иначе пролистал бы страницу под ней. Кончилась, сменила сторону или заметно ускорилась — это уже следующий свайп, его пропускаем дальше.
 */
function coast(sign: Sign, step: number, since: number): void {
  stopCoasting?.();
  let low = step;
  let timer = 0;
  const stop = () => {
    window.clearTimeout(timer);
    window.removeEventListener('wheel', swallow, true);
    stopCoasting = null;
  };
  const swallow = (e: WheelEvent) => {
    const now = sideways(e);
    if (!now) return;
    const fresh = e.timeStamp - since > SAME_MS;
    if (now.sign !== sign || (fresh && now.step > low * 1.8 + 10)) { stop(); return; }
    low = fresh ? Math.min(low, now.step) : now.step;
    if (e.cancelable) e.preventDefault();
    e.stopPropagation();
    window.clearTimeout(timer);
    timer = window.setTimeout(stop, QUIET_MS);
  };
  timer = window.setTimeout(stop, QUIET_MS);
  window.addEventListener('wheel', swallow, { capture: true, passive: false });
  stopCoasting = stop;
}

/**
 * Свайп двумя пальцами по тачпаду. Браузер отдаёт его прокруткой вбок (`wheel`), без начала и конца. Один свайп — одно срабатывание, остаток съедает
 * [`coast`]. Движение вбок забираем с первого события: иначе браузер счёл бы его жестом «назад». Область внутри важнее той, что снаружи.
 */
export function attachWheel(area: HTMLElement, { start, move, end }: WheelSwipeHandlers): () => void {
  let drag: { sign: Sign; shift: number } | null = null;
  let timer = 0;

  const rest = () => {
    window.clearTimeout(timer);
    const left = drag;
    drag = null;
    if (left) end(false, left.sign, left.shift);
  };
  const wheel = (e: WheelEvent) => {
    const now = sideways(e);
    // отменённое уже забрал тот, кто внутри
    if (!now || e.defaultPrevented || scrollsItself(e.target, area)) return;
    if (drag && drag.sign !== now.sign) rest();
    if (!drag) {
      if (!start(now.sign)) return;
      drag = { sign: now.sign, shift: 0 };
    }
    if (e.cancelable) e.preventDefault();
    drag.shift += now.step;
    if (drag.shift < DISTANCE) {
      window.clearTimeout(timer);
      timer = window.setTimeout(rest, QUIET_MS);
      move(drag.shift, drag.sign);
      return;
    }
    const done = drag;
    drag = null;
    window.clearTimeout(timer);
    coast(done.sign, now.step, e.timeStamp);
    end(true, done.sign, done.shift);
  };

  area.addEventListener('wheel', wheel, { passive: false });
  return () => {
    window.clearTimeout(timer);
    area.removeEventListener('wheel', wheel);
  };
}
