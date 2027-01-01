import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import type { CommandRow } from './model';
import { useCommandText } from './useCommandText';
import styles from './Commands.module.css';

/** «Пока вы говорили, в дневнике стало 13 серий. Поставить 15?» Строка уже пересчитана от свежей записи. */
export function Stale({ row, confirm, skip }: { row: CommandRow; confirm: () => void; skip: () => void }) {
  const { t } = useTranslation('site');
  const { values } = useCommandText();
  const { before, after } = row;
  if (!before || !after) return null;
  const counted = before.progress !== after.progress && before.status === after.status && before.rating === after.rating;
  return (
    <div className={styles.ask}>
      <p className={styles.warn}>{counted
        ? t('commands.stale.episodes', { count: before.progress, next: after.progress })
        : t('commands.stale.other', { now: values(before, row), next: values(after, row) })}</p>
      <div className={styles.actions}>
        <Button size="sm" variant="fill" onClick={confirm}>{counted ? t('commands.stale.set', { value: after.progress }) : t('commands.stale.write')}</Button>
        <Button size="sm" onClick={skip}>{counted ? t('commands.stale.keep', { value: before.progress }) : t('commands.stale.leave')}</Button>
      </div>
    </div>
  );
}
