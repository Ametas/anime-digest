import { useEffect, useRef } from 'react';
import { build, draw, type Particle, step } from './fx';
import type { Season } from './model';
import styles from './SeasonFx.module.css';

interface Props {
  season: Season;
  /** Светлая тема: частицы берут цвета для светлого фона. */
  light: boolean;
  /** Эффекты разрешены (выбор администратора, личное согласие, «уменьшить движение»). */
  on: boolean;
}

/** Слой сезонных эффектов поверх фона и под содержимым: снег, лепестки, светлячки, листопад. Холст декоративный и неинтерактивный; в скрытой вкладке не рисует. */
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
    const size = () => {
      dpr = Math.min(2, window.devicePixelRatio || 1);
      w = window.innerWidth;
      h = window.innerHeight;
      el.width = w * dpr;
      el.height = h * dpr;
      ps = build(season, light, w, h);
    };
    const loop = (ts: number) => {
      const dt = Math.min(0.05, (ts - last) / 1000 || 0);
      last = ts;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);
      step(ps, dt, season, light, w, h);
      ps.forEach((p) => draw(ctx, p, season, ts / 1000, light));
      raf = requestAnimationFrame(loop);
    };
    const onVisibility = () => {
      cancelAnimationFrame(raf);
      if (!document.hidden) { last = performance.now(); raf = requestAnimationFrame(loop); }
    };
    size();
    raf = requestAnimationFrame(loop);
    window.addEventListener('resize', size);
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener('resize', size);
      document.removeEventListener('visibilitychange', onVisibility);
      ctx.clearRect(0, 0, el.width, el.height);
    };
  }, [season, light, on]);
  return <canvas ref={canvas} className={styles.fx} aria-hidden="true" />;
}
