import { ApiError } from '@anime-hub/api/admin';
import { useTranslation } from '@anime-hub/i18n';
import { Accordion, AccordionItem, Badge, Button, EmptyState, ExternalLink, Panel, SkeletonRows, toast } from '@anime-hub/ui';
import { Cluster } from '../../shared/Cluster';
import styles from './Editorial.module.css';
import { type EditorialSearch, type EditorialStatus, searching, useDecideTopic, useEditorialBusy, useMoreTopics, useTopics } from './useEditorial';

/** Что сейчас делает поиск тем и чем кончился прошлый: иначе не понять, работает он или ничего не нашёл. */
function SearchStatus({ search }: { search: EditorialSearch }) {
  const { t } = useTranslation('admin');
  const active = searching(search);
  const n = search.checked.length;
  const text = search.state === 'running' && search.current ? t('editorial.topics.search.checking', { name: search.current })
    : search.state === 'done' && search.found === 0 ? t(n > 0 ? 'editorial.topics.search.nothing' : 'editorial.topics.search.noIdeas')
      : t(`editorial.topics.search.${search.state}`, { count: search.found });
  const bad = !active && (search.state !== 'done' || search.found === 0);
  return (
    <div role="status">
      <p className={bad ? styles.warn : styles.hint}>{text}{n > 0 && ` ${t('editorial.topics.search.progress', { checked: n, found: search.found })}`}</p>
      {n > 0 && (
        <Accordion type="single" collapsible>
          <AccordionItem value="log" title={t('editorial.topics.search.log')}>
            <ul className={styles.facts}>
              {search.checked.map((c, i) => <li key={i}>{c.name}: {t(`editorial.topics.search.verdict.${c.verdict}`)}</li>)}
            </ul>
          </AccordionItem>
        </Accordion>
      )}
    </div>
  );
}

/** Запас тем рубрики: предлагает модель, решает владелец. Темы на одобрение приходят и в чат модерации. */
export function TopicsPanel({ data }: { data: EditorialStatus }) {
  const { t } = useTranslation('admin');
  const busy = useEditorialBusy();
  const q = useTopics(data.rubric);
  const topics = q.data?.items ?? [];
  const search = q.data?.search;
  const waiting = searching(search);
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
          onClick={() => more.mutate(undefined, { onError: (e) => toast(t(e instanceof ApiError && e.status === 409 ? 'editorial.topics.enough' : 'editorial.error')) })}>{t('editorial.topics.more')}</Button>
      </Cluster>
      {search && <SearchStatus search={search} />}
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
