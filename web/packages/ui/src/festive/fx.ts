/** Сезон частиц. Сайт выбирает его сам (дата, выбор администратора и пользователя): сюда приходит готовое значение. */
export type Season = 'winter' | 'spring' | 'summer' | 'autumn';

/**
 * Сезонные частицы: снег, лепестки сакуры, светлячки, листопад. Параметры перенесены из демо без изменений: число, цвета для тёмной и светлой темы,
 * радиус, скорости, размах покачивания; `up` — частицы поднимаются (светлячки), `rot` — вращаются (лепестки и листья), `twinkle` — мерцают.
 */
interface Config {
  n: number;
  col: { d: readonly string[]; l: readonly string[] };
  r: readonly [number, number];
  vy: readonly [number, number];
  vx: readonly [number, number];
  amp: readonly [number, number];
  up: boolean;
  rot?: boolean;
  twinkle?: boolean;
}

export const FXCFG: Record<Season, Config> = {
  winter: { n: 70, col: { d: ['rgba(255,255,255,.85)'], l: ['#8cbbe9', '#a6cbf1', '#74a9dd'] }, r: [1.4, 3.8], vy: [22, 55], vx: [-6, 6], amp: [10, 28], up: false },
  spring: { n: 38, col: { d: ['#f9b8cb', '#f5a3bd', '#fbd0dc'], l: ['#f4a3bb', '#f7b6c8', '#ee93b0'] }, r: [4.5, 7.5], vy: [18, 42], vx: [10, 30], amp: [10, 26], up: false, rot: true },
  summer: { n: 36, col: { d: ['#f3e6a6', '#e9d78c'], l: ['#f2a31b', '#e6b422'] }, r: [1.2, 2.8], vy: [-16, -6], vx: [-4, 4], amp: [10, 26], up: true, twinkle: true },
  autumn: { n: 34, col: { d: ['#f08a2c', '#e25b27', '#f0b030', '#c9512a'], l: ['#e8791c', '#d4501e', '#e9a21f', '#b9431a'] }, r: [5, 8.5], vy: [26, 56], vx: [-8, 12], amp: [18, 40], up: false, rot: true },
};

export interface Particle {
  x: number; y: number; r: number; vy: number; vx: number; amp: number; sp: number; ph: number; rot: number; vr: number; tw: number; a: number; c: string;
}

export type Rand = () => number;
const range = (rand: Rand, [a, b]: readonly [number, number]) => a + rand() * (b - a);

/** Новая частица: сверху (у светлячков — снизу) за краем экрана, а при первом заполнении — где угодно. */
export function spawn(season: Season, light: boolean, w: number, h: number, anywhere: boolean, rand: Rand = Math.random): Particle {
  const c = FXCFG[season];
  const palette = c.col[light ? 'l' : 'd'];
  return {
    x: rand() * w,
    y: anywhere ? rand() * h : c.up ? h + 20 : -20,
    r: range(rand, c.r), vy: range(rand, c.vy), vx: range(rand, c.vx), amp: range(rand, c.amp),
    sp: range(rand, [0.5, 1.4]), ph: range(rand, [0, 6.28]), rot: range(rand, [0, 6.28]), vr: range(rand, [-1.4, 1.4]), tw: range(rand, [1, 2.4]), a: range(rand, [0.55, 0.95]),
    c: palette[Math.floor(rand() * palette.length)]!,
  };
}

/** Сколько частиц на экран такого размера: от 24, растёт с площадью, не больше +40% к базовому. */
export function particleCount(season: Season, w: number, h: number): number {
  return Math.max(24, Math.round(FXCFG[season].n * Math.min(1.4, (w * h) / 1_024_000)));
}

export function build(season: Season, light: boolean, w: number, h: number, rand: Rand = Math.random): Particle[] {
  return Array.from({ length: particleCount(season, w, h) }, () => spawn(season, light, w, h, true, rand));
}

/** Шаг движения: сдвиг, переход через боковые края, замена частиц, ушедших за верх или низ. Меняет `ps` на месте. */
export function step(ps: Particle[], dt: number, season: Season, light: boolean, w: number, h: number, rand: Rand = Math.random): void {
  ps.forEach((p, i) => {
    p.y += p.vy * dt;
    p.x += p.vx * dt;
    if (p.x > w + 40) p.x = -40;
    else if (p.x < -40) p.x = w + 40;
    if (p.y > h + 30 || p.y < -30) ps[i] = spawn(season, light, w, h, false, rand);
  });
}

/** Рисует частицу: снежинки и светлячки — круг (в светлой теме у снега тонкий контур), лепестки и листья — кривые с вращением; светлячки мерцают. */
export function draw(ctx: CanvasRenderingContext2D, p: Particle, season: Season, t: number, light: boolean): void {
  ctx.save();
  ctx.translate(p.x + Math.sin(t * p.sp + p.ph) * p.amp, p.y);
  ctx.globalAlpha = p.a * (season === 'summer' ? 0.35 + 0.65 * Math.abs(Math.sin(t * p.tw + p.ph)) : 1);
  ctx.fillStyle = p.c;
  ctx.beginPath();
  if (season === 'winter' || season === 'summer') {
    ctx.arc(0, 0, p.r, 0, 6.2832);
    ctx.fill();
    if (season === 'winter' && light) {
      ctx.strokeStyle = 'rgba(70,120,185,.55)';
      ctx.lineWidth = 0.8;
      ctx.stroke();
    }
  } else {
    const r = p.r;
    ctx.rotate(p.rot + t * p.vr);
    if (season === 'spring') {
      ctx.moveTo(0, -r);
      ctx.bezierCurveTo(r * 0.95, -r * 0.6, r * 0.7, r * 0.6, 0, r * 0.55);
      ctx.bezierCurveTo(-r * 0.7, r * 0.6, -r * 0.95, -r * 0.6, 0, -r);
    } else {
      ctx.moveTo(0, -r);
      ctx.quadraticCurveTo(r * 0.9, -r * 0.1, 0, r);
      ctx.quadraticCurveTo(-r * 0.9, -r * 0.1, 0, -r);
    }
    ctx.fill();
  }
  ctx.restore();
}
