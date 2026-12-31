import { ApiError } from '@anime-hub/api/admin';
import { useTranslation } from '@anime-hub/i18n';
import { Accordion, AccordionItem, Badge, Button, EmptyState, ExternalLink, LiveList, Panel, SkeletonRows, toast } from '@anime-hub/ui';
import { Cluster } from '../../shared/Cluster';
import styles from './Editorial.module.css';
import { type EditorialSearch, type EditorialStatus, type EditorialTopic, type Rubric, searching, useDecideTopic, useEditorialBusy, useMoreTopics, useTopics, twin } from './useEditorial';

/** Что сейчас делает поиск тем и чем кончился прошлый: иначе не понять, работает он или ничего не нашёл. */
function SearchStatus({ search }: { search: EditorialSearch }) {
  const { t } = useTranslation('admin');
  const active = searching(search);
  const n = search.checked.length;
  const text = search.state === 'running' && search.current ? t('editorial.topics.search.checking', { name: search.current })
    : search.state === 'done' && search.found === 0 ? t(n > 0 ? 'editorial.topics.search.nothing' : 'editorial.topics.search.noIdeas')
      : t(`editorial.topics.search.${search.state}`, { count: search.found });
  const trouble = active ? null : search.trouble;
  const bad = !active && (search.state !== 'done' || search.found === 0);
  return (
    <div role="status">
      <p className={bad ? styles.warn : styles.hint}>{text}{n > 0 && ` ${t('editorial.topics.search.progress', { checked: n, found: search.found })}`}</p>
      {trouble && (
        <div className={styles.trouble}>
          <p>{t('editorial.topics.search.trouble', { model: trouble.model, step: t(`editorial.topics.search.step.${trouble.step}`) })} {t(`editorial.topics.search.cause.${trouble.cause}`)}</p>
          {trouble.detail && <code>{trouble.detail}</code>}
        </div>
      )}
      {!active && search.source_error && <div className={styles.trouble}><code>{search.source_error}</code></div>}
      {n > 0 && (
        <Accordion type="single" collapsible>
          <AccordionItem value="log" title={t('editorial.topics.search.log')}>
            <ul className={`${styles.facts} ${styles.log}`}>
              {search.checked.map((c, i) => <li key={i}>{c.name}: {t(`editorial.topics.search.verdict.${c.verdict}`)}</li>)}
            </ul>
          </AccordionItem>
        </Accordion>
      )}
    </div>
  );
}

/** Тема одной строкой: решение под рукой, угол, варианты опроса и факты с цитатами раскрываются по нажатию. */
function TopicRow({ topic, rubric }: { topic: EditorialTopic; rubric: Rubric }) {
  const { t } = useTranslation('admin');
  const busy = useEditorialBusy();
  const decide = useDecideTopic(rubric);
  const settle = (approve: boolean) => decide.mutate({ id: topic.id, approve }, { onError: () => toast.error(t('editorial.error')) });
  return (
    <div className={styles.topic}>
      <AccordionItem value={String(topic.id)} title={
        <Cluster>
          {topic.question}
          <Badge tone={topic.state === 'approved' ? 'ok' : 'warn'}>{t(`editorial.topics.state.${topic.state}`)}</Badge>
        </Cluster>
      }>
        <div className={styles.details}>
          {topic.angle && <p className={styles.hint}>{topic.angle}</p>}
          {topic.options.length > 0 && <p className={styles.hint}>{topic.options.join(' · ')}</p>}
          {topic.facts.length > 0 && (
            <ul className={styles.facts} aria-label={t('editorial.topics.facts')}>
              {topic.facts.map((f) => <li key={f.quote}>{f.fact}<q>{f.quote}</q></li>)}
            </ul>
          )}
          {topic.source && <ExternalLink href={topic.source}>{t('editorial.topics.source')}</ExternalLink>}
        </div>
      </AccordionItem>
      <Cluster>
        {topic.state !== 'approved' && <Button size="sm" variant="fill" disabled={busy} aria-label={t('editorial.topics.approveOne', { topic: topic.question })}
          onClick={() => settle(true)}>{t('editorial.topics.approve')}</Button>}
        <Button size="sm" variant="outline" disabled={busy} aria-label={t('editorial.topics.rejectOne', { topic: topic.question })}
          onClick={() => settle(false)}>{t('editorial.topics.reject')}</Button>
      </Cluster>
    </div>
  );
}

/** Запас тем рубрики: предлагает модель, решает владелец. Темы на одобрение приходят и в чат модерации. */
export function TopicsPanel({ data, onModel }: { data: EditorialStatus; /** Перейти к выбору модели: без неё тем не будет. */ onModel?: () => void }) {
  const { t } = useTranslation('admin');
  const busy = useEditorialBusy();
  const q = useTopics(data.rubric);
  const topics = q.data?.items ?? [];
  const search = q.data?.search;
  const waiting = searching(search);
  const more = useMoreTopics(data.rubric);
  const noModel = data.settings.model == null;
  return (
    <Panel title={t('editorial.topics.title')} aside={t('editorial.topics.count', { n: topics.length })} flow>
      <p className={styles.hint}>{t(`editorial.topics.hint.${twin(data.rubric)}`)}</p>
      {noModel && <p className={styles.warn} role="alert">{t('editorial.topics.noModel')}</p>}
      <Cluster>
        {noModel && onModel && <Button onClick={onModel}>{t('editorial.topics.toModel')}</Button>}
        <Button variant="outline" disabled={busy || noModel || waiting} loading={more.isPending || waiting}
          onClick={() => more.mutate(undefined, { onError: (e) => toast.error(t(e instanceof ApiError && e.status === 409 ? 'editorial.topics.enough' : 'editorial.error')) })}>{t('editorial.topics.more')}</Button>
      </Cluster>
      {search && <SearchStatus search={search} />}
      {q.isPending && <SkeletonRows rows={3} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('editorial.error')}</p>}
      {q.data && topics.length === 0 && <EmptyState title={t('editorial.topics.empty')} />}
      {q.data && (
        <Accordion type="single" collapsible asChild>
          <LiveList aria-label={t('editorial.topics.title')} items={topics.map((topic) => ({ key: String(topic.id), node: <TopicRow topic={topic} rubric={data.rubric} /> }))} />
        </Accordion>
      )}
    </Panel>
  );
}
