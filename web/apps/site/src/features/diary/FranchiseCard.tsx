import { useTranslation } from '@anime-hub/i18n';
import { Cover, OverlayButton, Progress, useRise } from '@anime-hub/ui';
import type { components } from '@anime-hub/api/site';
import { glyphOf } from './model';
import { useOpenTitle } from './useOpenTitle';
import styles from './cards.module.css';

type Franchise = components['schemas']['DiaryFranchise'];

/** Карточка франшизы: несколько записей одной франшизы; полоса — сколько из них завершено. */
export function FranchiseCard({ franchise }: { franchise: Franchise }) {
  const { t } = useTranslation('site');
  const { openFranchise } = useOpenTitle();
  const rise = useRise();
  const share = franchise.entries_count === 0 ? 0 : (franchise.completed_count / franchise.entries_count) * 100;
  return (
    <li {...rise} className={styles.card}>
      <div data-tilt className={styles.cover}>
        <Cover src={franchise.poster_url} seed={franchise.id} glyph={glyphOf(franchise.name)} meta={t('diary.franchise.label')} title={franchise.name} />
        <OverlayButton aria-label={franchise.name} onClick={() => openFranchise(franchise.id)} />
      </div>
      <Progress value={share} aria-label={t('diary.franchise.progress', { name: franchise.name })} />
      <div className={styles.foot}>
        <span>{t('diary.franchise.done', { completed: franchise.completed_count, total: franchise.entries_count })}</span>
      </div>
    </li>
  );
}
