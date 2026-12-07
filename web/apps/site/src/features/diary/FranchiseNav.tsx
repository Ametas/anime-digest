import { useTranslation } from '@anime-hub/i18n';
import { Button, ChevronLeftIcon, ChevronRightIcon } from '@anime-hub/ui';
import type { components } from '@anime-hub/api/site';
import { useOpenTitle } from './useOpenTitle';
import styles from './TitleSheet.module.css';

type Member = components['schemas']['FranchiseTitle'];

/** Стрелки по тайтлам той же франшизы поверх обложки в порядке выхода и «N / M»: переход открывает соседний тайтл в этой же шторке. */
export function FranchiseNav({ members, currentId }: { members: Member[]; currentId: number }) {
  const { t } = useTranslation('site');
  const { openTitle } = useOpenTitle();
  const at = members.findIndex((m) => m.id === currentId);
  if (members.length < 2 || at < 0) return null;
  const prev = members[at - 1];
  const next = members[at + 1];
  return (
    <div className={styles.nav}>
      <Button size="iconSm" variant="onFill" disabled={!prev} aria-label={prev ? t('diary.sheet.prevTitle', { name: prev.name }) : t('diary.sheet.noPrev')} onClick={() => prev && openTitle(prev.id)}>
        <ChevronLeftIcon />
      </Button>
      <span className={styles.navAt} aria-live="polite">{t('diary.sheet.position', { current: at + 1, total: members.length })}</span>
      <Button size="iconSm" variant="onFill" disabled={!next} aria-label={next ? t('diary.sheet.nextTitle', { name: next.name }) : t('diary.sheet.noNext')} onClick={() => next && openTitle(next.id)}>
        <ChevronRightIcon />
      </Button>
    </div>
  );
}
