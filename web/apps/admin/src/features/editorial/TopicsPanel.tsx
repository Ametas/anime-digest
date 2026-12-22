import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, EmptyState, ExternalLink, Panel, SkeletonRows, toast } from '@anime-hub/ui';
import { useEffect, useState } from 'react';
import { Cluster } from '../../shared/Cluster';
import styles from './Editorial.module.css';
import { type EditorialStatus, useDecideTopic, useEditorialBusy, useMoreTopics, useTopics } from './useEditorial';

// Дольше модель не отвечает: перестаём ждать, просьбу можно повторить.
const PATIENCE_MS = 90_000;

/** Запас тем рубрики: предлагает модель, решает владелец. Темы на одобрение приходят и в чат модерации. */
export function TopicsPanel({ data }: { data: EditorialStatus }) {
  const { t } = useTranslation('admin');
  const busy = useEditorialBusy();
  // Сколько тем было в момент просьбы: пока число не выросло, новые ещё готовятся.
  const [asked, setAsked] = useState<number | null>(null);
  const q = useTopics(data.rubric, asked !== null);
  const topics = q.data ?? [];
  const waiting = asked !== null && topics.length <= asked;
  useEffect(() => {
    if (asked === null) return;
    const timer = setTimeout(() => setAsked(null), PATIENCE_MS);
    return () => clearTimeout(timer);
  }, [asked]);
  const more = useMoreTopics(data.rubric);
  const decide = useDecideTopic(data.rubric);
  const noModel = data.settings.model == null;
  const failed = { onError: () => toast(t('editorial.error')) };
  return (
    <Panel title={t('editorial.topics.title')} aside={t('editorial.topics.count', { n: topics.length })} flow>
      <p className={styles.hint}>{t(`editorial.topics.hint.${data.rubric}`)}</p>
      {noModel && <p className={styles.warn} role="alert">{t('editorial.topics.noModel')}</p>}
      <Cluster>
        <Button variant="outline" disabled={busy || noModel || waiting} loading={more.isPending || waiting}
          onClick={() => more.mutate(undefined, { onSuccess: (list) => setAsked(list.length), ...failed })}>{t('editorial.topics.more')}</Button>
        {waiting && <span className={styles.hint} role="status">{t('editorial.topics.waiting')}</span>}
      </Cluster>
      {q.isPending && <SkeletonRows rows={3} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('editorial.error')}</p>}
      {q.data && topics.length === 0 && <EmptyState title={t('editorial.topics.empty')} />}
      {topics.length > 0 && (
        <ul className={styles.topics} aria-label={t('editorial.topics.title')}>
          {topics.map((topic) => (
            <li key={topic.id} className={styles.topic}>
              <Cluster>
                <b>{topic.question}</b>
                <Badge tone={topic.state === 'approved' ? 'ok' : 'warn'}>{t(`editorial.topics.state.${topic.state}`)}</Badge>
              </Cluster>
              {topic.angle && <p className={styles.hint}>{topic.angle}</p>}
              {topic.options.length > 0 && <p className={styles.hint}>{topic.options.join(' · ')}</p>}
              {topic.facts.length > 0 && (
                <ul className={styles.facts} aria-label={t('editorial.topics.facts')}>
                  {topic.facts.map((f) => <li key={f.quote}>{f.fact}<q>{f.quote}</q></li>)}
                </ul>
              )}
              {topic.source && <ExternalLink href={topic.source}>{t('editorial.topics.source')}</ExternalLink>}
              <Cluster>
                {topic.state !== 'approved' && <Button size="sm" variant="fill" disabled={busy} aria-label={t('editorial.topics.approveOne', { topic: topic.question })}
                  onClick={() => decide.mutate({ id: topic.id, approve: true }, failed)}>{t('editorial.topics.approve')}</Button>}
                <Button size="sm" variant="outline" disabled={busy} aria-label={t('editorial.topics.rejectOne', { topic: topic.question })}
                  onClick={() => decide.mutate({ id: topic.id, approve: false }, failed)}>{t('editorial.topics.reject')}</Button>
              </Cluster>
            </li>
          ))}
        </ul>
      )}
    </Panel>
  );
}
