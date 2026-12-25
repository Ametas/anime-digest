import { useTranslation } from '@anime-hub/i18n';
import { Button, OverlayButton, Skeleton, useRise } from '@anime-hub/ui';
import { Link } from 'react-router';
import { useContinue, useEntryPreview, usePatchEntry } from './hooks';
import { type Media, withMedia, wordsFor } from '../media';
import { episodesTotal, maxProgress } from './model';
import { TitleCover } from './TitleCover';
import { useOpenTitle } from './useOpenTitle';
import { WatchButton } from './WatchButton';
import { sheetIntent } from './loadContent';
import styles from './ContinueSlab.module.css';

/**
 * Блок «Продолжить»: последняя запись «Смотрю». Обложка — фон блока на всю площадь, по наведению слегка приближается; нажатие на блок открывает тайтл.
 * Предел серии считает `model`, значение сохраняет API (абсолютным числом). Пока записей «Смотрю» нет — подсказка с переходом в поиск.
 */
export function ContinueSlab({ media = 'anime' }: { media?: Media }) {
  const { t } = useTranslation('site');
  const latest = useContinue(media);
  const context = wordsFor(media);
  const preview = useEntryPreview();
  const patch = usePatchEntry(latest.data?.title.id);
  const rise = useRise();
  const { openTitle } = useOpenTitle();
  // пока запись не пришла, на месте блока заглушка той же высоты: экран не прыгает, когда блок появится
  if (latest.isPending) return <Skeleton height="clamp(340px, 16vw, 460px)" />;
  if (!latest.data) {
    return (
      <section {...rise} data-snow className={styles.slab} aria-label={t('diary.continue.label')}>
        <div className={styles.content}>
          <span className={styles.tag}>{t('diary.continue.emptyTag')}</span>
          <h2>{t('diary.continue.emptyTitle', { context })}</h2>
          <p>{t('diary.continue.emptyHint', { context })}</p>
          <Button asChild variant="light"><Link to={withMedia('/search', media)}>{t('diary.continue.openSearch')}</Link></Button>
        </div>
      </section>
    );
  }
  const { entry, saving } = preview(latest.data);
  const max = maxProgress(entry);
  const caughtUp = entry.progress >= max;
  const next = Math.min(entry.progress + 1, max);
  const total = episodesTotal(entry);
  const meta = [entry.title.kind ? t(`diary.kind.${entry.title.kind}`, { defaultValue: entry.title.kind.toUpperCase() }) : null, entry.title.year].filter(Boolean).join(', ');
  return (
    <section {...rise} data-snow className={styles.slab} aria-label={t('diary.continue.label')}>
      <div className={styles.cover}>
        <TitleCover title={entry.title} fill />
        <OverlayButton aria-label={t('diary.continue.open', { name: entry.title.name })} {...sheetIntent} onClick={() => openTitle(entry.title.id)} />
      </div>
      <div className={styles.content}>
        <span className={styles.tag}>{t('diary.continue.tag')}</span>
        <h2>{entry.title.name}</h2>
        <p>{[caughtUp ? (total === null ? t('diary.continue.caughtUpOpen', { progress: entry.progress, context }) : t('diary.continue.caughtUp', { progress: entry.progress, total, context })) : total === null ? t('diary.continue.nextOpen', { next, context }) : t('diary.continue.next', { next, total, context }), meta].filter(Boolean).join(' · ')}</p>
        <div className={styles.acts}>
          {!caughtUp && <Button radial variant="light" disabled={saving} onClick={() => patch.step(entry, 1)}>{t('diary.continue.mark', { next, context })}</Button>}
          <Button radial variant="onFill" disabled={entry.progress <= 0 || saving} onClick={() => patch.step(entry, -1)}>{t('diary.continue.unmark', { context })}</Button>
          <WatchButton titleId={entry.title.id} name={entry.title.name} media={media} variant="onFill" />
        </div>
      </div>
    </section>
  );
}
