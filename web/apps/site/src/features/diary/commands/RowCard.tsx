import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, CloseIcon, PencilIcon, Progress } from '@anime-hub/ui';
import { shareOf } from '../model';
import type { CommandRow } from './model';
import { RowEditor } from './RowEditor';
import { RowHead } from './RowHead';
import { Stale } from './Stale';
import { isSame, type Talk } from './talk';
import { useCommandText } from './useCommandText';
import styles from './Commands.module.css';

/** Было → станет: серии с разницей, статус, оценка и потеря дат. */
function Changes({ row }: { row: CommandRow }) {
  const { t } = useTranslation('site');
  const { episodes } = useCommandText();
  const { before, after } = row;
  if (!after) return null;
  const was = before?.progress ?? 0;
  const diff = after.progress - was;
  const total = row.episodes_total ?? null;
  const share = (n: number) => shareOf(n, total);
  const restatus = before?.status !== after.status;
  const rerate = (before?.rating ?? null) !== (after.rating ?? null);
  return (
    <div className={styles.changes}>
      {(after.status !== 'planned' || diff !== 0) && (
        <p className={styles.count}>
          <span className={styles.big}>{after.progress}</span>
          <span className={styles.meta}>{total ? t('commands.of', { total }) : episodes(after.progress).replace(/^\d+\s*/, '')}</span>
          {diff !== 0 && <Badge tone={diff > 0 ? 'fill' : 'warn'} aria-label={t('commands.was', { was, now: after.progress })}>{diff > 0 ? `+${diff}` : `−${-diff}`}</Badge>}
        </p>
      )}
      {total != null && after.status !== 'planned' && <Progress value={share(after.progress)} from={diff > 0 ? share(was) : 0} aria-label={t('diary.progressOf', { name: row.display_name })} />}
      <p className={styles.chips}>
        <Badge tone={restatus ? 'ok' : 'off'}>{t(`diary.status.${after.status}`)}</Badge>
        {restatus && <s className={styles.old}>{before ? t(`diary.status.${before.status}`) : t('commands.absent')}</s>}
        {after.rating != null && <span className={styles.rating}>{t('diary.rating.entry', { value: after.rating })}</span>}
        {rerate && before?.rating != null && <s className={styles.old}>{t('diary.rating.entry', { value: before.rating })}</s>}
      </p>
      {row.dates_reset && <p className={styles.warn}>{t('commands.dates')}</p>}
      {isSame(row) && <p className={styles.meta}>{t('commands.same')}</p>}
    </div>
  );
}

/** Нарушенное правило дневника и самый короткий способ его исправить. */
function Issue({ row, talk, busy }: { row: CommandRow; talk: Talk; busy: boolean }) {
  const { t } = useTranslation('site');
  const issue = row.issue!;
  const top = row.ceiling ?? 0;
  return (
    <div className={styles.ask}>
      <p className={styles.warn} role="alert">{t(`commands.issue.${issue}`, { count: top })}</p>
      <div className={styles.actions}>
        {issue === 'progress_above_ceiling' && top > 0 && <Button size="sm" variant="fill" disabled={busy} onClick={() => void talk.edit({ id: row.id, set: { progress: top } })}>{t('commands.stale.set', { value: top })}</Button>}
        {issue === 'source_planned_only'
          ? <Button size="sm" variant="fill" disabled={busy} onClick={() => void talk.edit({ id: row.id, set: { status: 'planned' } })}>{t('commands.toPlans')}</Button>
          : <Button size="sm" disabled={busy} onClick={() => talk.open(row.id)}>{t('commands.fix')}</Button>}
      </div>
    </div>
  );
}

interface Props { row: CommandRow; talk: Talk; editing: boolean; busy: boolean; /** Фразу исправляют: карточка недействительна. */ locked: boolean }

/** Карточка черновика. */
export function RowCard({ row, talk, editing, busy, locked }: Props) {
  const { t } = useTranslation('site');
  const name = row.display_name;
  if (!row.included) {
    return (
      <section className={`${styles.card} ${styles.out}`} aria-label={name}>
        <RowHead small title={row} meta={t('commands.excluded')} action={<Button size="sm" disabled={busy || locked} onClick={() => void talk.include(row.id)}>{t('commands.include')}</Button>} />
      </section>
    );
  }
  return (
    <section className={[styles.card, editing && styles.active, row.issue && styles.bad].filter(Boolean).join(' ')} aria-label={name} inert={locked}>
      <RowHead title={row} action={(
        <>
          {!editing && row.action !== 'create_from_source' && <Button size="iconSm" variant="ghost" aria-label={t('commands.editTitle', { name })} disabled={busy} onClick={() => talk.open(row.id)}><PencilIcon /></Button>}
          <Button size="iconSm" variant="ghost" aria-label={t('commands.exclude', { name })} disabled={busy} onClick={() => talk.exclude(row.id)}><CloseIcon /></Button>
        </>
      )} />
      {editing
        ? <RowEditor row={row} busy={busy} edit={talk.edit} close={() => talk.open(null)} />
        : row.issue === 'stale_entry'
          ? <Stale row={row} confirm={() => talk.confirm(row.id)} skip={() => talk.exclude(row.id)} />
          : <><Changes row={row} />{row.issue && <Issue row={row} talk={talk} busy={busy} />}</>}
    </section>
  );
}
