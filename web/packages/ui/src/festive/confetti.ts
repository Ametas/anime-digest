import { confettiPieces } from './festive';
import { reducedMotion } from '../hooks/useReducedMotion';

/** Конфетти на 3.4 секунды поверх экрана (при выборе праздника администратором и включении оформления). С «уменьшить движение» не показывается. */
export function fireConfetti(): void {
  if (reducedMotion()) return;
  const canvas = document.createElement('canvas');
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const w = window.innerWidth;
  const h = window.innerHeight;
  canvas.style.cssText = 'position:fixed;inset:0;width:100%;height:100%;z-index:60;pointer-events:none';
  canvas.width = w * dpr;
  canvas.height = h * dpr;
  canvas.setAttribute('aria-hidden', 'true');
  document.body.appendChild(canvas);
  const ctx = canvas.getContext('2d');
  if (!ctx) { canvas.remove(); return; }
  const ps = confettiPieces(w, h);
  const t0 = performance.now();
  let last = t0;
  const frame = (ts: number) => {
    const dt = Math.min(0.05, (ts - last) / 1000);
    last = ts;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    for (const p of ps) {
      p.vy += 260 * dt;
      p.x += (p.vx + Math.sin((ts / 300) * p.sw) * 40) * dt;
      p.y += p.vy * dt;
      p.rot += p.vr * dt;
      ctx.save();
      ctx.translate(p.x, p.y);
      ctx.rotate(p.rot);
      ctx.fillStyle = p.c;
      ctx.fillRect(-p.r / 2, -p.r / 4, p.r, p.r / 2);
      ctx.restore();
    }
    if (ts - t0 < 3400) requestAnimationFrame(frame);
    else canvas.remove();
  };
  requestAnimationFrame(frame);
}
