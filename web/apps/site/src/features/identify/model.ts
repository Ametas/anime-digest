import type { components } from '@anime-hub/api/site';

export type IdentifyResponse = components['schemas']['IdentifyResponse'];
export type IdentifyItem = components['schemas']['IdentifyItem'];

/** Доля высоты, которую срезаем сверху и снизу при «чистой» попытке: кнопка «Назад» плеера сверху и подпись серии снизу. */
export const CROP_TOP = 0.03;
export const CROP_BOTTOM = 0.06;

/** Область кадра без полос интерфейса плеера: `[x, y, ширина, высота]` в пикселях. Чистая функция: геометрию проверяем без холста. */
export function cropRect(width: number, height: number): [number, number, number, number] {
  const top = Math.round(height * CROP_TOP);
  const bottom = Math.round(height * CROP_BOTTOM);
  return [0, top, width, Math.max(1, height - top - bottom)];
}

/** Время сцены `м:сс` (или `ч:мм:сс` у длинных серий). */
export function formatAt(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const ss = String(s % 60).padStart(2, '0');
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`;
}
