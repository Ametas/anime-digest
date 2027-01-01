import { useTranslation } from '@anime-hub/i18n';
import { Carousel, Switch } from '@anime-hub/ui';
import { useId, useState } from 'react';
import { Link } from 'react-router';
import { shelfPath } from '../catalog/paths';
import { useFranchise } from '../diary';
import { type Media, wordsFor } from '../media';
import { CoverCard } from './CoverCard';
import { useSimilar } from './hooks';
import styles from './TitleScreen.module.css';

/** Франшиза по порядку выхода, текущий тайтл отмечен; переключатель «Только основная история» прячет побочные (по признаку из каталога). */
export function FranchiseRail({ franchiseId, currentId, guest }: { franchiseId: number; currentId: number; guest: boolean }) {
  const { t } = useTranslation('site');
  const [mainOnly, setMainOnly] = useState(true);
  const franchise = useFranchise(franchiseId, mainOnly, guest);
  const switchId = useId();
  const titles = franchise.data?.titles ?? [];
  // одному тайтлу лента не нужна, если и скрытых побочных нет
  if (franchise.isSuccess && titles.length < 2 && franchise.data.hidden === 0) return null;
  return (
    <section className={styles.rail} aria-labelledby={`${switchId}-h`}>
      <header className={styles.railHead}>
        <h2 id={`${switchId}-h`}>{t('titlePage.franchise')}</h2>
        {franchise.data?.page && <Link className={styles.watchOrder} to={shelfPath('anime', 'franchise', franchise.data.page)}>{t('titlePage.order')}</Link>}
        <label className={styles.toggle} htmlFor={switchId}>
          <Switch id={switchId} checked={mainOnly} onCheckedChange={setMainOnly} />
          {t('titlePage.mainOnly')}
        </label>
      </header>
      {titles.length > 0 && (
        <Carousel label={t('titlePage.franchise')} prevLabel={t('diary.strip.prev')} nextLabel={t('diary.strip.next')}>
          {titles.map((m, i) => <CoverCard key={m.id} title={m} order={i + 1} current={m.id === currentId} />)}
        </Carousel>
      )}
    </section>
  );
}

/** «С этим смотрят»: похожие по спискам Shikimori. Пока список не загружен или он пуст — блока нет. */
export function SimilarRail({ id, guest, media }: { id: number; guest: boolean; media: Media }) {
  const { t } = useTranslation('site');
  const label = t('titlePage.similar', { context: wordsFor(media) });
  const similar = useSimilar(id, guest);
  const items = similar.data?.items ?? [];
  if (items.length === 0) return null;
  return (
    <section className={styles.rail} aria-label={label}>
      <header className={styles.railHead}>
        <h2>{label}</h2>
        {similar.data?.page && <Link className={styles.watchOrder} to={shelfPath(media, 'like', similar.data.page)}>{t('titlePage.allSimilar')}</Link>}
      </header>
      <Carousel label={label} prevLabel={t('diary.strip.prev')} nextLabel={t('diary.strip.next')}>
        {items.map((m) => <CoverCard key={m.id} title={m} />)}
      </Carousel>
    </section>
  );
}
