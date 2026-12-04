import { useTranslation } from '@anime-hub/i18n';
import { Cover, Progress } from '@anime-hub/ui';
import type { components } from '@anime-hub/api/site';
import { glyphOf } from './model';
import styles from './rows.module.css';

type Franchise = components['schemas']['DiaryFranchise'];

/** Строка франшизы для режима «Список». */
export function FranchiseRow({ franchise }: { franchise: Franchise }) {
  const { t } = useTranslation('site');
  const share = franchise.entries_count === 0 ? 0 : (franchise.completed_count / franchise.entries_count) * 100;
  return (
    <li className={styles.row}>
      <Cover className={styles.thumb} src={franchise.poster_url} seed={franchise.id} glyph={glyphOf(franchise.name)} />
      <div className={styles.main}>
        <span className={styles.name}>{franchise.name}</span>
        <span className={styles.orig}>{t('diary.franchise.label')}</span>
      </div>
      <div className={styles.progress}>
        <span>{t('diary.franchise.done', { completed: franchise.completed_count, total: franchise.entries_count })}</span>
        <Progress value={share} aria-label={t('diary.franchise.progress', { name: franchise.name })} />
      </div>
    </li>
  );
}
