/**
 * Мишура на логотипе: тысячи тонких щетинок вдоль волнистой оси, слои от тёмного к светлому, случайный наклон. Приём «веточки слоями» из
 * zachrissondev/christmas-lights (MIT). Рисуется один раз с фиксированным seed: вид всегда один и тот же.
 */
const W = 70;
const H = 22;
const BASE = [47, 158, 99] as const;

function mulberry(seed: number): () => number {
  let s = seed;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const shade = (k: number) => `rgb(${BASE.map((v) => Math.round(k < 0 ? v * (1 + k) : v + (255 - v) * k)).join(',')})`;
const axis = (u: number) => 11 + 2.6 * Math.sin((u / W) * Math.PI * 2 + 0.6);

export function drawTinsel(canvas: HTMLCanvasElement): void {
  const g = canvas.getContext('2d');
  if (!g) return;
  const dpr = Math.max(2, Math.min(3, window.devicePixelRatio || 1));
  canvas.width = W * dpr;
  canvas.height = H * dpr;
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  g.lineCap = 'round';
  const rr = mulberry(11);
  g.strokeStyle = shade(-0.7);
  g.lineWidth = 1.3;
  g.beginPath();
  for (let i = 4; i <= W - 4; i += 2) {
    if (i === 4) g.moveTo(i, axis(i));
    else g.lineTo(i, axis(i));
  }
  g.stroke();
  const layers: [number, number, number, number][] = [[0.9, -0.6, 8.5, 0.9], [1.0, -0.4, 8, 0.8], [1.15, -0.2, 7.2, 0.75], [1.5, 0.05, 6.2, 0.65], [2.4, 0.35, 5, 0.6]];
  for (const [step, tone, size, width] of layers) {
    g.lineWidth = width;
    for (let u = 3; u <= W - 3; u += step) {
      const uu = u + (rr() - 0.5) * step;
      const py = axis(uu) + (rr() - 0.5) * 4.5;
      const tan = Math.atan2(axis(uu + 1) - axis(uu - 1), 2);
      const ang = tan + (rr() < 0.5 ? 1 : -1) * (Math.PI / 2) + (rr() - 0.5) * 1.25;
      const taper = Math.pow(Math.min(1, Math.min(uu, W - uu) / 10), 0.6);
      const len = size * (0.65 + rr() * 0.55) * taper;
      g.strokeStyle = shade(tone + (rr() - 0.5) * 0.22);
      g.beginPath();
      g.moveTo(uu, py);
      g.lineTo(uu + Math.cos(ang) * len, py + Math.sin(ang) * len);
      const a2 = ang + (rr() < 0.5 ? 0.5 : -0.5);
      const mx = uu + Math.cos(ang) * len * 0.45;
      const my = py + Math.sin(ang) * len * 0.45;
      g.moveTo(mx, my);
      g.lineTo(mx + Math.cos(a2) * len * 0.4, my + Math.sin(a2) * len * 0.4);
      g.stroke();
    }
  }
  for (let i = 0; i < 26; i++) {
    g.fillStyle = i % 3 ? 'rgba(255,255,255,.9)' : '#ffd66b';
    g.beginPath();
    g.arc(5 + rr() * (W - 10), axis(30) + (rr() - 0.5) * 13, 0.55 + rr() * 0.5, 0, 6.283);
    g.fill();
  }
}
