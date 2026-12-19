import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, CountUp, Cover, Panel, Progress } from '@anime-hub/ui';
import { type CSSProperties, useState } from 'react';
import styles from './Demos.module.css';

const TOTAL = 12;
const SPARKS = 7;
// Ключи счётчика и искр — с префиксами: они соседи в одном списке, а числа совпадают (серия 3 и третий всплеск), и при равных ключах React
// оставлял на странице старые счётчики.

/** Пример записи дневника на первом экране: ±1 серия меняет прогресс и подсказку о следующей серии. Только локальное состояние, без запросов. */
export function DemoDiary() {
  const { t, i18n } = useTranslation('site');
  const [ep, setEp] = useState(6);
  const [sparks, setSparks] = useState(0);
  const done = ep >= TOTAL;
  const pct = Math.round((ep / TOTAL) * 100);
  const step = (d: number) => {
    const next = Math.max(0, Math.min(TOTAL, ep + d));
    if (next > ep) setSparks((s) => s + 1);
    setEp(next);
  };
  const avg = new Intl.NumberFormat(i18n.language, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  return (
    <div className={styles.stage} role="group" aria-label={t('landing.demo.label')}>
      <Panel className={styles.cont}>
        <Cover glyph={t('landing.demo.title').charAt(0)} seed={7} className={styles.contCover} />
        <div className={styles.contBody}>
          <Badge tone="lav" className={styles.status}>{t('landing.demo.status')}</Badge>
          <p className={styles.contTitle}>{t('landing.demo.title')}</p>
          <div className={styles.stepper}>
            <Button radial size="iconSm" aria-label={t('landing.demo.less')} disabled={ep === 0} onClick={() => step(-1)}>−</Button>
            <output key={`ep-${ep}`} className={styles.count} aria-live="polite">{t('landing.demo.count', { ep, total: TOTAL })}</output>
            <Button radial size="iconSm" aria-label={t('landing.demo.more')} disabled={done} onClick={() => step(1)}>+</Button>
            {sparks > 0 && (
              <span key={`sparks-${sparks}`} className={styles.sparks} aria-hidden="true">
                {Array.from({ length: SPARKS }, (_, i) => <i key={i} style={{ '--a': `${(360 / SPARKS) * i + sparks * 23}deg` } as CSSProperties} />)}
              </span>
            )}
          </div>
          <span className={styles.muted}>{done ? t('landing.demo.done') : t('landing.demo.percent', { value: pct })}</span>
          <Progress value={pct} aria-label={t('landing.demo.percent', { value: pct })} />
        </div>
      </Panel>
      <Panel className={styles.toast} role="status">
        <span className={styles.dot} aria-hidden="true" />
        <div>
          <b>{done ? t('landing.demo.finished') : t('landing.demo.next', { ep: ep + 1 })}</b>
          <small>{done ? t('landing.demo.finishedHint') : t('landing.demo.nextHint')}</small>
        </div>
      </Panel>
      <ul className={styles.mini}>
        <li><small>{t('landing.demo.year')}</small><b><CountUp value={142} /></b><small>{t('landing.demo.episodes')}</small></li>
        <li><small>{t('landing.demo.avg')}</small><b><CountUp value={79} format={(n) => avg.format(n / 10)} /></b><small>{t('landing.demo.of10')}</small></li>
        <li><small>{t('landing.demo.genre')}</small><b className={styles.genre}>{t('landing.demo.genreValue')}</b><small>{t('landing.demo.genreCount')}</small></li>
      </ul>
    </div>
  );
}
