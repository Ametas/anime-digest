import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Dot, EmptyState, LiveList, Panel, SkeletonRows, toast } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { Link } from 'react-router';
import { Cluster } from '../../shared/Cluster';
import { PostActions, postPath, type Rubric, rubricLabel, rubricPath, useEditorialBusy, useMoreTopics } from '../editorial';
import styles from './Today.module.css';
import { type Task, useAttention } from './useAttention';

function Row({ tone, title, hint, children }: { tone: 'warn' | 'bad'; title: ReactNode; hint: ReactNode; children: ReactNode }) {
  return (
    <div className={styles.task}>
      <div className={styles.what}><b><Dot tone={tone} />{title}</b><span>{hint}</span></div>
      <Cluster>{children}</Cluster>
    </div>
  );
}

const Go = ({ to, children }: { to: string; children: ReactNode }) => <Button asChild size="sm" variant="ghost"><Link to={to}>{children}</Link></Button>;

/** Рубрике нечего рассказывать: поиск тем запускается прямо отсюда. */
function FindTopics({ rubric }: { rubric: Rubric }) {
  const { t } = useTranslation('admin');
  const busy = useEditorialBusy();
  const more = useMoreTopics(rubric);
  return <Button size="sm" disabled={busy && !more.isPending} loading={more.isPending}
    onClick={() => more.mutate(undefined, { onSuccess: () => toast.success(t('today.searching')), onError: () => toast.error(t('editorial.error')) })}>{t('today.find')}</Button>;
}

function TaskRow({ task }: { task: Task }) {
  const { t } = useTranslation('admin');
  const { dayMonth } = useFormat();
  switch (task.kind) {
    case 'post': return (
      <Row tone="warn" title={rubricLabel(t, task.post.rubric)} hint={t('today.task.post', { author: task.post.author, day: dayMonth(task.post.day) })}>
        <Go to={postPath(task.post)}>{t('today.read')}</Go>
        <PostActions post={task.post} rubric={task.post.rubric ?? undefined} full />
      </Row>
    );
    case 'provider': return (
      <Row tone="bad" title={task.name} hint={t('today.task.provider')}><Go to={`/catalog?p=${encodeURIComponent(task.name)}`}>{t('today.look')}</Go></Row>
    );
    case 'quarantine': return (
      <Row tone="warn" title={t('nav.pages.quarantine')} hint={t('today.task.quarantine', { count: task.count })}><Go to="/catalog/quarantine">{t('today.sort')}</Go></Row>
    );
    default: return (
      <Row tone="warn" title={rubricLabel(t, task.rubric)} hint={t(`today.task.${task.kind}`, { count: task.count })}>
        {task.kind === 'noTopics' && <FindTopics rubric={task.rubric} />}
        <Go to={rubricPath(task.rubric, task.kind === 'noModel' ? 'how' : 'topics')}>{t(task.kind === 'topics' ? 'today.choose' : 'today.look')}</Go>
      </Row>
    );
  }
}

/** «Нужно решение»: всё, что стоит без владельца. Решённое сворачивается, счётчик рядом с заголовком меняется. */
export function Attention() {
  const { t } = useTranslation('admin');
  const { tasks, partial } = useAttention();
  return (
    <Panel title={t('today.attention')} aside={tasks && tasks.length > 0 ? <Badge key={tasks.length} tone="warn">{tasks.length}</Badge> : undefined}>
      {!tasks && <SkeletonRows rows={3} aria-label={t('common.loading')} />}
      {tasks && <LiveList aria-label={t('today.attention')} items={tasks.map((task) => ({ key: task.key, node: <TaskRow task={task} /> }))} />}
      {partial && <p role="alert" className={styles.warn}>{t('today.partial')}</p>}
      {tasks?.length === 0 && !partial && <EmptyState title={t('today.clear')}>{t('today.clearHint')}</EmptyState>}
    </Panel>
  );
}
