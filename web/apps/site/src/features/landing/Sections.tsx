import { useTranslation } from '@anime-hub/i18n';
import { Accordion, AccordionItem, Appear, Badge, Panel } from '@anime-hub/ui';
import { Link } from 'react-router';
import { PlanCards } from '../plan';
import { PRIVACY_PAGE } from '../visits';
import { LoginButton } from './LoginButton';
import styles from './Landing.module.css';

/** Импорт списков: откуда можно перенести дневник. */
export function ImportBlock() {
  const { t } = useTranslation('site');
  const items = t('landing.import.items', { returnObjects: true }) as { name: string; how: string }[];
  return (
    <section className={styles.section} aria-labelledby="landing-import">
      <Appear><h2 id="landing-import" className={styles.h2}>{t('landing.import.title')}</h2></Appear>
      <ol className={styles.imp}>
        {items.map((x, i) => (
          <li key={x.name}>
            <Appear delay={i * 90} className={styles.lift}>
              <Panel className={styles.impCard}>
                <span className={styles.num} aria-hidden="true">{i + 1}</span>
                <b>{x.name}</b>
                <span className={styles.muted}>{x.how}</span>
              </Panel>
            </Appear>
          </li>
        ))}
      </ol>
    </section>
  );
}

/** Тарифы: цены и лимиты из публичной ручки API, кнопка у каждой карточки прижата к низу. */
export function PlansBlock() {
  const { t } = useTranslation('site');
  return (
    <section id="plans" className={styles.section} aria-labelledby="landing-plans">
      <Appear><h2 id="landing-plans" className={styles.h2}>{t('landing.plans.title')}</h2></Appear>
      <Appear delay={90}>
        <PlanCards
          guest
          badge={(p) => (p.price_stars > 0 ? <Badge tone="pro">{t('landing.plans.badge')}</Badge> : null)}
          action={(p) => (
            <LoginButton variant={p.price_stars > 0 ? 'fill' : 'outline'}>
              {p.price_stars > 0 ? t('landing.plans.try', { name: p.name }) : t('landing.plans.start')}
            </LoginButton>
          )}
        />
      </Appear>
    </section>
  );
}

/** Частые вопросы гостя. */
export function FaqBlock() {
  const { t } = useTranslation('site');
  const items = t('landing.faq.items', { returnObjects: true }) as { q: string; a: string }[];
  return (
    <section className={styles.section} aria-labelledby="landing-faq">
      <Appear><h2 id="landing-faq" className={styles.h2}>{t('landing.faq.title')}</h2></Appear>
      <Appear delay={90}>
        <Accordion type="single" collapsible>
          {items.map((x) => <AccordionItem key={x.q} value={x.q} title={x.q}>{x.a}</AccordionItem>)}
        </Accordion>
      </Appear>
    </section>
  );
}

/** Последний призыв и подвал. */
export function FinalBlock() {
  const { t } = useTranslation('site');
  return (
    <>
      <section className={`${styles.section} ${styles.final}`} aria-labelledby="landing-final">
        <Appear className={styles.finalBody}>
          <h2 id="landing-final" className={styles.h2}>{t('landing.final.title')}</h2>
          <p className={styles.lead}>{t('landing.final.lead')}</p>
          <LoginButton />
        </Appear>
      </section>
      <footer className={styles.footer}>
        <span>{t('landing.footer.brand')}</span>
        <Link to={PRIVACY_PAGE}>{t('visits.privacy.title')}</Link>
        <span>{t('landing.footer.data')}</span>
      </footer>
    </>
  );
}
