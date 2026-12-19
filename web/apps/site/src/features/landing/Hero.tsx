import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { type CSSProperties, Fragment } from 'react';
import { DemoDiary } from './DemoDiary';
import { scrollToSection } from './hooks';
import { LoginButton } from './LoginButton';
import styles from './Landing.module.css';

/** Первый экран: заголовок появляется по словам, рядом — живой пример дневника. */
export function Hero({ still }: { still: boolean }) {
  const { t } = useTranslation('site');
  const words = t('landing.hero.title').split(' ');
  const facts = t('landing.hero.facts', { returnObjects: true }) as string[];
  return (
    <section className={styles.hero} aria-labelledby="landing-title">
      <div className={styles.heroText}>
        <h1 id="landing-title" className={styles.h1}>
          {words.map((w, i) => (
            <Fragment key={i}>
              <span className={styles.word} style={{ '--w': i } as CSSProperties}>{w}</span>{' '}
            </Fragment>
          ))}
        </h1>
        <p className={styles.lead}>{t('landing.hero.lead')}</p>
        <div className={styles.acts}>
          <LoginButton />
          <Button onClick={() => scrollToSection('catalog', still)}>{t('landing.hero.catalog')}</Button>
        </div>
        <ul className={styles.facts}>
          {facts.map((f) => <li key={f}>{f}</li>)}
        </ul>
        <p className={styles.hint}><span className={styles.hintDot} aria-hidden="true" />{t('landing.hero.hint')}</p>
      </div>
      <DemoDiary />
    </section>
  );
}
