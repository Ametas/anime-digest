/** Сторона итоговой иконки, px. Сервер режет её на уровни 128…1024. */
export const OUT = 1024;
/** Видимый круг иконки внутри рамки: 52 из 80 единиц макета, то есть 65% ширины картинки. */
export const DISK = 0.65;
export const ZOOM_MIN = 0.5;
export const ZOOM_MAX = 4;

/** Положение исходной картинки: `zoom` 1 — вписана с запасом так, чтобы закрыть весь квадрат; сдвиг в пикселях итогового квадрата. */
export interface Placement { zoom: number; dx: number; dy: number }

export const centered: Placement = { zoom: 1, dx: 0, dy: 0 };

/** Прямоугольник, в который рисуется картинка `w`×`h` в итоговом квадрате. */
export function rect(w: number, h: number, p: Placement): { x: number; y: number; width: number; height: number } {
  const scale = Math.max(OUT / w, OUT / h) * p.zoom;
  const width = w * scale;
  const height = h * scale;
  return { x: (OUT - width) / 2 + p.dx, y: (OUT - height) / 2 + p.dy, width, height };
}

/** Центр картинки не уходит за пределы квадрата: её всегда можно вернуть, а пустая иконка не получится. */
export function clamp(p: Placement): Placement {
  const limit = OUT / 2;
  return {
    zoom: Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, p.zoom)),
    dx: Math.min(limit, Math.max(-limit, p.dx)),
    dy: Math.min(limit, Math.max(-limit, p.dy)),
  };
}

/** Сдвиг на экране (px предпросмотра шириной `shown`) в сдвиг итогового квадрата. */
export function drag(p: Placement, moveX: number, moveY: number, shown: number): Placement {
  const k = OUT / shown;
  return clamp({ ...p, dx: p.dx + moveX * k, dy: p.dy + moveY * k });
}
