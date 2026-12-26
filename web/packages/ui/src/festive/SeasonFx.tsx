import { useEffect, useRef } from 'react';
import { onDecorFrame } from '../hooks/decor';
import { build, covered, draw, type Particle, type Season, softStamps, step, swayed } from './fx';
import styles from './SeasonFx.module.css';

export type { Season };

interface Props {
  season: Season;
  /** Светлая тема: частицы берут цвета для светлого фона. */
  light: boolean;
  /** Эффекты разрешены (выбор администратора, личное согласие, «уменьшить движение»). */
  on: boolean;
}

/** Видимые блоки-стёкла: под ними частицы рисуются мягкими. */
const glass = (h: number) => [...document.querySelectorAll('[data-glass]')].map((el) => el.getBoundingClientRect()).filter((b) => b.bottom > 0 && b.top < h);

/**
 * Слой сезонных эффектов поверх фона и под содержимым: снег, лепестки, светлячки, листопад. Холст декоративный и неинтерактивный. Кадры — общие с остальным
 * декором (`hooks/decor`): 30 в секунду; без фокуса, в скрытой вкладке и под открытой шторкой снег стоит.
 */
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
    let stamp = softStamps(season, dpr);
    const paint = (ts: number, dt: number) => {
      const t = ts / 1000;
      const boxes = glass(h);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);
      step(ps, dt / 1000, season, light, w, h);
      ps.forEach((p) => draw(ctx, p, season, t, light, covered(boxes, swayed(p, t), p.y), stamp, dpr));
    };
    const size = () => {
      dpr = Math.min(2, window.devicePixelRatio || 1);
      w = window.innerWidth;
      h = window.innerHeight;
      el.width = w * dpr;
      el.height = h * dpr;
      ps = build(season, light, w, h);
      stamp = softStamps(season, dpr);
      // первый кадр сразу: декор может стоять (открыты настройки), а смена размера очищает холст
      paint(performance.now(), 0);
    };
    size();
    window.addEventListener('resize', size);
    const stop = onDecorFrame(paint);
    return () => {
      window.removeEventListener('resize', size);
      stop();
      ctx.clearRect(0, 0, el.width, el.height);
    };
  }, [season, light, on]);
  return <canvas ref={canvas} className={styles.fx} aria-hidden="true" />;
}
