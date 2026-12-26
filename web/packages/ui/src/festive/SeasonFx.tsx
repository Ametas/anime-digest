import { useEffect, useRef } from 'react';
import { onAwake } from '../hooks/awake';
import { build, draw, type Particle, type Season, step } from './fx';
import styles from './SeasonFx.module.css';

export type { Season };

interface Props {
  season: Season;
  /** Светлая тема: частицы берут цвета для светлого фона. */
  light: boolean;
  /** Эффекты разрешены (выбор администратора, личное согласие, «уменьшить движение»). */
  on: boolean;
}

/** Слой сезонных эффектов поверх фона и под содержимым: снег, лепестки, светлячки, листопад. Холст декоративный и неинтерактивный; в окне без фокуса и в скрытой вкладке не рисует, после возврата ждёт, пока страница дорисуется. */
export function SeasonFx({ season, light, on }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const el = canvas.current;
    const ctx = el?.getContext('2d');
    if (!el || !ctx) return;
    if (!on) { ctx.clearRect(0, 0, el.width, el.height); return; }
    let w = 0;
    let h = 0;
    let dpr = 1;
    let ps: Particle[] = [];
    let raf = 0;
    let last = performance.now();
    // Декоративный фон не требует 120–240 перерисовок в секунду на быстрых дисплеях.
    const interval = 1000 / 60;
    let next = last;
    const size = () => {
      dpr = Math.min(2, window.devicePixelRatio || 1);
      w = window.innerWidth;
      h = window.innerHeight;
      el.width = w * dpr;
      el.height = h * dpr;
      ps = build(season, light, w, h);
    };
    const loop = (ts: number) => {
      raf = requestAnimationFrame(loop);
      if (ts + 0.5 < next) return;
      next = ts - next >= interval ? ts + interval : next + interval;
      const dt = Math.max(0, Math.min(0.05, (ts - last) / 1000));
      last = ts;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);
      step(ps, dt, season, light, w, h);
      ps.forEach((p) => draw(ctx, p, season, ts / 1000, light));
    };
    const run = (awake: boolean) => {
      cancelAnimationFrame(raf);
      if (awake) {
        last = performance.now();
        next = last;
        raf = requestAnimationFrame(loop);
      }
    };
    size();
    run(!document.hidden);
    window.addEventListener('resize', size);
    const stop = onAwake(run);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener('resize', size);
      stop();
      ctx.clearRect(0, 0, el.width, el.height);
    };
  }, [season, light, on]);
  return <canvas ref={canvas} className={styles.fx} aria-hidden="true" />;
}
