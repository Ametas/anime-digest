import marks from '../../../../../../libs/go/mascots/eyes.json';
import { BASE_POSE } from './mascots';

/**
 * Свечение глаз фоновых маскотов (docs/mascot-eye-glow.md): разметка из общей библиотеки контуров и расчёт силы эффекта.
 * Глаз — `[cx, cy, угол°, rx, ry]` в координатах контура 1024 × 1536, стороны — для зрителя. Нет разметки — только контур.
 * У другой позы свои глаза, цвет и зрачок общие: в профиль глаз один, у закрытых список пустой.
 */
export type Eye = readonly [number, number, number, number, number];
export interface EyeMarks {
  /** Собственный цвет глаз. */
  color: string;
  /** Круглый зрачок с двумя кольцами или вертикальный с одним кольцом. */
  pupil: 'slit' | 'round';
  eyes: readonly Eye[];
  poses: Readonly<Record<string, readonly Eye[]>>;
}

interface RawMarks {
  color: string;
  pupil: string;
  eyes: number[][];
  poses?: Record<string, number[][]>;
}

const readEyes = (raw: number[][]): Eye[] => raw.filter((e): e is [number, number, number, number, number] => e.length === 5 && e.every(Number.isFinite));

/** Разметка из JSON общей библиотеки: проверяем форму, неподходящую запись пропускаем (маскот останется с одним контуром). */
function readMarks(raw: Record<string, RawMarks>): Record<string, EyeMarks> {
  const out: Record<string, EyeMarks> = {};
  for (const [id, m] of Object.entries(raw)) {
    const eyes = readEyes(m.eyes);
    const poses = Object.fromEntries(Object.entries(m.poses ?? {}).map(([pose, list]) => [pose, readEyes(list)]));
    if ((m.pupil === 'slit' || m.pupil === 'round') && parseColor(m.color) && eyes.length > 0) out[id] = { color: m.color, pupil: m.pupil, eyes, poses };
  }
  return out;
}

const MARKS = readMarks(marks);

/** Разметка маскота в позе; без позы — в исходной. Закрытые глаза и поза без разметки — `null`, рисуется только контур. */
export function eyesOf(id: string, pose?: string): EyeMarks | null {
  const marks = MARKS[id];
  if (!marks || pose === undefined || pose === BASE_POSE) return marks ?? null;
  const eyes = marks.poses[pose] ?? [];
  return eyes.length > 0 ? { ...marks, eyes } : null;
}

/** Начальные значения пилота: свечение 28 %, дымка 64 %. */
export const GLOW = 0.28;
export const HAZE = 0.64;

/** `#rgb`, `#rrggbb` или `rgb(r g b)` / `rgb(r, g, b)` → каналы 0…1 без линеаризации; иначе `null`. */
export function parseColor(value: string): [number, number, number] | null {
  const v = value.trim();
  const hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(v)?.[1];
  if (hex) {
    const full = hex.length === 3 ? [...hex].map((c) => c + c).join('') : hex;
    return [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16) / 255) as [number, number, number];
  }
  const rgb = /^rgba?\(\s*([\d.]+)[\s,]+([\d.]+)[\s,]+([\d.]+)/i.exec(v);
  return rgb ? [Number(rgb[1]) / 255, Number(rgb[2]) / 255, Number(rgb[3]) / 255] : null;
}

/** Усиление для тусклых цветов: эмпирическая яркость на тёмном фоне, фон 0.07 и порог 0.52 фиксированы, предел — 2. */
export function glowGain([r, g, b]: readonly [number, number, number], auto = true): number {
  if (!auto) return 1;
  const l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return Math.min(2, Math.max(1, ((0.52 - 0.07) / Math.max(0.01, l - 0.07)) ** 2));
}

/** Сила эффекта `v` из положения регулятора `x` (0…1): до `k` — линейно с усилением, дальше плавно до единицы без раннего насыщения. */
export function glowValue(x: number, gain: number): number {
  const k = 0.5 / gain;
  return x <= k ? x * gain : 0.5 + (0.5 * (x - k)) / (1 - k);
}
