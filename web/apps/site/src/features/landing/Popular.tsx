import { useTranslation } from '@anime-hub/i18n';
import { Appear, SearchField, SkeletonCards } from '@anime-hub/ui';
import { useState } from 'react';
import { CoverCard } from '../title';
import { usePopular } from './hooks';
import styles from './Landing.module.css';

const norm = (s: string) => s.trim().toLowerCase().replaceAll('ё', 'е');

/** Каталог без входа: популярные тайтлы карточками, каждая ведёт на публичную страницу тайтла. Поле фильтрует показанное. */
export function Popular() {
  const { t } = useTranslation('site');
  const popular = usePopular();
  const [q, setQ] = useState('');
  const needle = norm(q);
  const items = (popular.data ?? []).filter((x) => !needle || norm(`${x.name} ${x.name_orig}`).includes(needle));
  return (
    <section id="catalog" className={styles.section} aria-labelledby="landing-catalog">
      <Appear className={styles.head}>
        <h2 id="landing-catalog" className={styles.h2}>{t('landing.catalog.title')}</h2>
        <p className={styles.lead}>{t('landing.catalog.lead')}</p>
      </Appear>
      <Appear delay={90}>
        <SearchField value={q} onValueChange={setQ} label={t('landing.catalog.search')} clearLabel={t('landing.catalog.clear')} placeholder={t('landing.catalog.placeholder')} />
      </Appear>
      {popular.isPending ? (
        <SkeletonCards count={8} rail aria-label={t('landing.catalog.loading')} />
      ) : popular.isError ? (
        <p role="alert" className={styles.muted}>{t('landing.catalog.error')}</p>
      ) : items.length > 0 ? (
        <ul className={styles.cards}>
          {items.map((x) => <CoverCard key={x.id} title={x} />)}
        </ul>
      ) : (
        <p className={styles.muted}>{t('landing.catalog.empty', { q })}</p>
      )}
    </section>
  );
}
