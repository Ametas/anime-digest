import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Field, Panel, SkeletonRows } from '@anime-hub/ui';
import type { components } from '@anime-hub/api/admin';
import { useState } from 'react';
import type { AdminError } from '../../api';
import { useArenaFormat } from './format';
import { useBattle, useBattleTurn, useBattleVote } from './hooks';
import styles from './Arena.module.css';

type Battle = components['schemas']['ArenaBattle'];
type Turn = Battle['turns'][number];
type SideCost = NonNullable<Turn['cost_a']>;

const VOTES = ['a', 'b', 'tie', 'bad'] as const;
/** Оценки одиночного диалога: сравнивать не с чем, поэтому только «хорошо» или «плохо». */
const SOLO_VOTES = ['good', 'bad'] as const;

function Costs({ cost, model }: { cost: SideCost | null | undefined; model: string }) {
  const { t } = useTranslation('admin');
  const { number } = useFormat();
  const { money, seconds } = useArenaFormat();
  if (!cost) return null;
  const u = cost.usage;
  return (
    <p className={styles.costs} data-testid={`cost-${model}`}>
      {money(cost.cost)} · {seconds(cost.latency_ms)}
      {u && <> · {t('arena.tokens', { input: number(u.input), output: number(u.output), cache: number(u.cache_read) })}</>}
    </p>
  );
}

function Side({ label, side, model, effort, cost }: { label: string; side: Turn['a']; model?: string; effort?: string | null; cost: SideCost | null | undefined }) {
  const { t } = useTranslation('admin');
  return (
    <section className={styles.side} aria-label={label}>
      <header className={styles.sideHead}>
        <Badge tone="lav">{label}</Badge>
        {model && <Badge tone="ok">{model}</Badge>}
        {model && effort && <Badge>{t(`arena.settings.effort.${effort}`)}</Badge>}
      </header>
      {side.text !== null && side.text !== undefined
        ? <p className={styles.reply}>{side.text}</p>
        : <p className={styles.fail} role="alert">{t('arena.failed', { error: side.error })}</p>}
      <Costs cost={cost} model={label} />
    </section>
  );
}

function Composer({ id, remaining }: { id: number; remaining: number }) {
  const { t } = useTranslation('admin');
  const [text, setText] = useState('');
  const turn = useBattleTurn(id);
  const error = turn.error as AdminError | null;
  return (
    <form
      className={styles.composer}
      onSubmit={(e) => {
        e.preventDefault();
        turn.mutate(text, { onSuccess: () => setText('') });
      }}
    >
      <Field multiline label={t('arena.followUp')} value={text} onChange={(e) => setText(e.target.value)} maxLength={4000} rows={3} error={error ? t('arena.error', { detail: error.message }) : undefined} />
      <Button type="submit" loading={turn.isPending} disabled={text.trim() === '' || remaining === 0}>{t('arena.send')}</Button>
    </form>
  );
}

/** Диалог арены: запросы, два ответа «A» и «B» без названий моделей, оценка вслепую. После оценки видны модели, стоимость, задержка и токены.
 *  Одиночный диалог (подключена одна модель): один ответ с названием модели и расходами сразу, оценка «хорошо» или «плохо». */
export function BattlePanel({ id }: { id: number }) {
  const { t } = useTranslation('admin');
  const q = useBattle(id);
  const vote = useBattleVote(id);
  if (q.isPending) return <Panel title={t('arena.battle')}><SkeletonRows rows={4} aria-label={t('common.loading')} /></Panel>;
  if (q.isError || !q.data) return <Panel title={t('arena.battle')}><p role="alert">{t('arena.loadFailed')}</p></Panel>;
  const b = q.data;
  const rated = b.vote != null;
  const votes = b.solo ? SOLO_VOTES : VOTES;
  const aside = rated ? t('arena.rated') : b.solo ? t('arena.solo.aside') : t('arena.blind');
  return (
    <Panel title={b.solo ? t('arena.solo.battleN', { id: b.id }) : t('arena.battleN', { id: b.id })} aside={aside} flow>
      {b.turns.map((turn) => (
        <div key={turn.idx} className={styles.turn}>
          <p className={styles.prompt}><b>{t('arena.you')}</b> {turn.prompt}</p>
          <div className={styles.sides}>
            <Side label={b.solo ? t('arena.solo.answer') : 'A'} side={turn.a} model={b.reveal?.model_a} effort={b.reveal?.effort_a} cost={turn.cost_a} />
            {!b.solo && <Side label="B" side={turn.b} model={b.reveal?.model_b ?? undefined} effort={b.reveal?.effort_b} cost={turn.cost_b} />}
          </div>
        </div>
      ))}
      {rated ? (
        <p className={styles.verdict} role="status">{b.solo ? t(`arena.solo.verdict.${b.vote}`) : t(`arena.verdict.${b.vote}`)}</p>
      ) : (
        <div role="group" aria-label={b.solo ? t('arena.solo.voteLabel') : t('arena.voteLabel')} className={styles.votes}>
          {votes.map((v) => (
            <Button key={v} variant={v === 'a' || v === 'b' || v === 'good' ? 'fill' : 'outline'} loading={vote.isPending && vote.variables === v} disabled={vote.isPending} onClick={() => vote.mutate(v)}>{b.solo ? t(`arena.solo.vote.${v}`) : t(`arena.vote.${v}`)}</Button>
          ))}
        </div>
      )}
      {b.can_continue && <Composer id={b.id} remaining={1} />}
    </Panel>
  );
}
