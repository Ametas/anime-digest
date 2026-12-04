/** Цвета ёлочных шариков и конфетти (перенесены из демо). Декор: в токены не входят. */
export const BULB_COLORS = ['#e5484d', '#f2b84b', '#4aa3ff', '#ff7ab8', '#a78bfa'] as const;

export interface GarlandBulb {
  x: number;
  y: number;
  /** Номер лампочки: от него зависят цвет и сдвиг мерцания. */
  k: number;
}

export interface GarlandShape {
  /** Путь провода: провисающие дуги между точками подвеса у верхнего края. */
  wire: string;
  bulbs: GarlandBulb[];
}

/**
 * Геометрия гирлянды на ширину экрана: дуги шириной 110 (узкий экран) или 150, по 2 или 3 лампочки на дугу, провис 24.
 * Лампочки лежат на квадратичной кривой провода (точки считаются по тем же формулам, что и сам провод).
 */
export function garlandShape(width: number): GarlandShape {
  const span = width < 600 ? 110 : 150;
  const per = width < 600 ? 2 : 3;
  const n = Math.ceil(width / span) + 1;
  const droop = 24;
  let wire = '';
  const bulbs: GarlandBulb[] = [];
  let k = 0;
  for (let i = 0; i < n; i++) {
    const x0 = i * span - span / 2 + (width % span) / 2;
    const x1 = x0 + span;
    const cx = x0 + span / 2;
    wire += `M${x0.toFixed(1)} -4Q${cx.toFixed(1)} ${droop} ${x1.toFixed(1)} -4`;
    for (let j = 1; j <= per; j++) {
      const t = j / (per + 1);
      const x = (1 - t) * (1 - t) * x0 + 2 * t * (1 - t) * cx + t * t * x1;
      const y = (1 - t) * (1 - t) * -4 + 2 * t * (1 - t) * droop + t * t * -4;
      bulbs.push({ x, y, k: k++ });
    }
  }
  return { wire, bulbs };
}

export interface ConfettiPiece {
  x: number; y: number; vx: number; vy: number; r: number; rot: number; vr: number; c: string; sw: number;
}

/** Конфетти: 110 прямоугольников над экраном, цвета лампочек. */
export function confettiPieces(w: number, h: number, rand: () => number = Math.random): ConfettiPiece[] {
  const between = (a: number, b: number) => a + rand() * (b - a);
  return Array.from({ length: 110 }, (_, i) => ({
    x: rand() * w, y: -20 - rand() * h * 0.4, vx: between(-60, 60), vy: between(120, 320), r: between(4, 8), rot: between(0, 6.28), vr: between(-8, 8), c: BULB_COLORS[i % BULB_COLORS.length]!, sw: between(2, 5),
  }));
}
