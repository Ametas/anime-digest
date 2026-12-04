import { useTranslation } from '@anime-hub/i18n';
import { Button, Cover, Progress, useRise } from '@anime-hub/ui';
import type { components } from '@anime-hub/api/site';
import { glyphOf } from './model';
import { useOpenTitle } from './useOpenTitle';
import styles from './rows.module.css';

type Franchise = components['schemas']['DiaryFranchise'];

/** Строка франшизы для режима «Список». */
export function FranchiseRow({ franchise }: { franchise: Franchise }) {
  const { t } = useTranslation('site');
  const { openFranchise } = useOpenTitle();
  const rise = useRise();
  const share = franchise.entries_count === 0 ? 0 : (franchise.completed_count / franchise.entries_count) * 100;
  return (
    <li {...rise} data-row className={styles.row}>
      <Cover className={styles.thumb} src={franchise.poster_url} seed={franchise.id} glyph={glyphOf(franchise.name)} />
      <div className={styles.main}>
        <Button variant="link" className={styles.name} onClick={() => openFranchise(franchise.id)}>{franchise.name}</Button>
        <span className={styles.orig}>{t('diary.franchise.label')}</span>
      </div>
      <div data-row-fixed className={styles.progress}>
        <span>{t('diary.franchise.done', { completed: franchise.completed_count, total: franchise.entries_count })}</span>
        <Progress value={share} aria-label={t('diary.franchise.progress', { name: franchise.name })} />
      </div>
    </li>
  );
}
