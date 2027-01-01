import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button } from '@anime-hub/ui';
import { type ReactNode, useEffect, useState } from 'react';
import { useNavigate } from 'react-router';
import { RowHead } from './RowHead';
import type { SavedRow, Saver, SaveSnapshot } from './saver';
import type { SaveState } from './saveRow';
import { Stale } from './Stale';
import type { Talk } from './talk';
import { useCommandText } from './useCommandText';
import styles from './Commands.module.css';

type Failed = Extract<SaveState, { kind: 'failed' }>;

/** «Повторить» после ожидания квоты: кнопка оживает сама, отправляет только человек. */
function Retry({ wait = 0, retry }: { wait?: number; retry: () => void }) {
  const { t } = useTranslation('site');
  const [ready, setReady] = useState(wait === 0);
  useEffect(() => {
    const timer = setTimeout(() => setReady(true), wait * 1000);
    return () => clearTimeout(timer);
  }, [wait]);
  return <Button size="sm" variant="fill" disabled={!ready} onClick={retry}>{t('commands.retry')}</Button>;
}

interface Props { saved: SavedRow; busy: boolean; saver: Saver; talk: Talk }

function Problem({ saved: { row }, state, busy, saver, talk }: Props & { state: Failed }) {
  const { t } = useTranslation('site');
  const navigate = useNavigate();
  const { why } = state;
  const full = why === 'limit' && state.limit != null;
  const buttons: Partial<Record<Failed['why'], ReactNode>> = {
    unclear: <Button size="sm" variant="fill" disabled={busy} onClick={() => void saver.check(row.id)}>{t('commands.check')}</Button>,
    invalid: <Button size="sm" variant="fill" disabled={busy} onClick={() => { saver.forget(row.id); void talk.restore(row); }}>{t('commands.fix')}</Button>,
    rate: <Retry wait={why === 'rate' ? state.retryAfter : 0} retry={() => saver.retry(row.id)} />,
    conflict: <Retry retry={() => saver.retry(row.id)} />,
    limit: <><Retry retry={() => saver.retry(row.id)} /><Button size="sm" onClick={() => void navigate('/pro')}>{t('commands.plan')}</Button></>,
  };
  const final = why === 'login' || why === 'forbidden';
  return (
    <div className={styles.ask}>
      <p className={styles.warn}>{full ? t('commands.failed.full', { used: state.used ?? state.limit, limit: state.limit }) : why === 'rate' && state.retryAfter ? t('commands.failed.wait', { seconds: state.retryAfter }) : t(`commands.failed.${why}`)}</p>
      <div className={styles.actions}>
        {buttons[why]}
        {!final && <Button size="sm" variant="ghost" disabled={busy} onClick={() => saver.skip(row.id)}>{t('commands.drop')}</Button>}
      </div>
    </div>
  );
}

function Saved(props: Props) {
  const { t } = useTranslation('site');
  const { values } = useCommandText();
  const { saved: { row, state }, busy, saver } = props;
  const open = state.kind === 'changed' || state.kind === 'ready' || state.kind === 'failed';
  const shown = state.kind === 'saved' ? state.entry : state.kind === 'same' ? (row.before ?? row.after) : row.after;
  const mark = { saved: 'ok', same: 'off', skipped: 'off', waiting: 'neutral', saving: 'neutral', changed: 'warn', ready: 'warn', failed: 'bad' } as const;
  return (
    <li className={open ? `${styles.card} ${styles.bad}` : styles.card} data-row-state={state.kind}>
      <RowHead small title={row} meta={shown && state.kind !== 'changed' ? values(shown, row) : undefined}
        action={<Badge tone={mark[state.kind]} className={state.kind === 'saved' ? styles.stamp : undefined}>{t(`commands.state.${state.kind}`)}</Badge>} />
      {state.kind === 'changed' && <Stale row={row} confirm={() => saver.confirm(row.id)} skip={() => saver.skip(row.id)} />}
      {state.kind === 'ready' && (
        <div className={styles.ask}>
          <p className={styles.warn}>{t('commands.ready')}</p>
          <div className={styles.actions}>
            <Retry retry={() => saver.retry(row.id)} />
            <Button size="sm" variant="ghost" disabled={busy} onClick={() => saver.skip(row.id)}>{t('commands.drop')}</Button>
          </div>
        </div>
      )}
      {state.kind === 'failed' && <Problem {...props} state={state} />}
    </li>
  );
}

/** Итоги по строкам: что записано, что ждёт решения. */
export function SavedList({ saving, saver, talk }: { saving: SaveSnapshot; saver: Saver; talk: Talk }) {
  return (
    <ul className={styles.list}>
      {saving.rows.map((saved) => <Saved key={saved.row.id} saved={saved} busy={saving.busy} saver={saver} talk={talk} />)}
    </ul>
  );
}
