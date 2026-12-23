import { useTranslation } from '@anime-hub/i18n';
import { useRise } from '@anime-hub/ui';
import { useEffect, useState } from 'react';
import { untilNewYear } from './model';
import styles from './FestStrip.module.css';

const ORNAMENTS = [
  { x: '38%', l: '8px', c: '#e5484d', d: '-0.4s' },
  { x: '44%', l: '15px', c: '#f2b84b', d: '-1.6s' },
  { x: '50%', l: '9px', c: '#4aa3ff', d: '-2.4s' },
  { x: '56%', l: '16px', c: '#ff7ab8', d: '-0.9s' },
  { x: '62%', l: '10px', c: '#a78bfa', d: '-3s' },
] as const;

const pad = (n: number) => String(n).padStart(2, '0');

/** Праздничная полоса на главной: до 7 января — «С Новым годом!», раньше — «С наступающим!» и отсчёт до Нового года, тикающий раз в секунду. Шарики на нитях — декор. */
export function FestStrip() {
  const { t } = useTranslation('site');
  const rise = useRise();
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const id = window.setInterval(() => { if (!document.hidden) setNow(new Date()); }, 1000);
    return () => window.clearInterval(id);
  }, []);
  const after = now.getMonth() === 0 && now.getDate() <= 7;
  const left = untilNewYear(now);
  return (
    <section {...rise} data-glass className={styles.fest} aria-label={t('look.fest.label')}>
      <span className={styles.orns} aria-hidden="true">
        {ORNAMENTS.map((o) => <i key={o.x} data-ambient style={{ '--x': o.x, '--l': o.l, '--c': o.c, '--d': o.d } as React.CSSProperties} />)}
      </span>
      <div className={styles.text}>
        <b>{after ? t('look.fest.happy', { year: now.getFullYear() }) : t('look.fest.soon')}</b>
        <span>{after ? t('look.fest.wish') : t('look.fest.until', { year: left.year })}</span>
      </div>
      {!after && (
        <div className={styles.count} role="timer" aria-label={t('look.fest.timer')}>
          <span><b>{left.days}</b>{t('look.fest.days')}</span>
          <span><b>{pad(left.hours)}</b>{t('look.fest.hours')}</span>
          <span><b>{pad(left.minutes)}</b>{t('look.fest.minutes')}</span>
          <span><b>{pad(left.seconds)}</b>{t('look.fest.seconds')}</span>
        </div>
      )}
    </section>
  );
}
