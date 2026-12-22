import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, DataTable, EmptyState, Panel, Sheet, Switch } from '@anime-hub/ui';
import { useState } from 'react';
import { Cluster } from '../../shared/Cluster';
import styles from './Editorial.module.css';
import { states } from './states';
import type { EditorialPost, Rubric } from './useEditorial';
import { WithdrawButton } from './WithdrawButton';

/** Чей текст: название модели, пока она пишет и когда написала; «шаблон», если модели нет или она не ответила. */
function Writer({ post }: { post: EditorialPost }) {
  const { t } = useTranslation('admin');
  const pending = post.state === 'queued' || post.state === 'preparing';
  if (post.model && (post.generated || pending)) return <Badge tone={post.generated ? 'ok' : 'neutral'}>{post.model}</Badge>;
  if (pending) return <Badge tone="off">{t('editorial.kind.template')}</Badge>;
  return <Badge tone={post.generated ? 'ok' : 'off'}>{t(post.generated ? 'editorial.kind.generated' : post.model ? 'editorial.kind.silent' : 'editorial.kind.template')}</Badge>;
}

export function PostsPanel({ posts, rubric }: { posts: EditorialPost[]; rubric: Rubric }) {
  const { t } = useTranslation('admin');
  const { dateTime, dayMonth } = useFormat();
  const [queueOnly, setQueueOnly] = useState(false);
  const rows = queueOnly ? posts.filter((post) => states[post.state]?.poll != null) : posts;
  const [selected, setOpen] = useState<EditorialPost | null>(null);
  const open = posts.find((p) => p.id === selected?.id && p.revision === selected.revision) ?? selected;
  const stateLabel = (p: EditorialPost) => {
    if (p.reason === 'withdrawn') return t('editorial.withdraw.state');
    if (p.state === 'preparing' && p.model) return t('editorial.posts.writing', { n: p.elapsed ?? 0 });
    return t(`editorial.state.${p.state}`);
  };
  return (
    <Panel title={t('editorial.posts.title')} aside={t('editorial.posts.count', { n: rows.length })} flow>
      <p className={styles.hint}>{t('editorial.posts.hint')}</p>
      <Cluster>
        <Switch aria-label={t('editorial.posts.queue')} checked={queueOnly} onCheckedChange={setQueueOnly} />
        {t('editorial.posts.queue')}
      </Cluster>
      {rows.length === 0 && <EmptyState title={t(queueOnly ? 'editorial.posts.noTasks' : 'editorial.posts.empty')} />}
      {rows.length > 0 && (
        <DataTable
          aria-label={t('editorial.posts.title')}
          minWidth={860}
          columns={[
            { key: 'day', label: t('editorial.posts.day') },
            { key: 'rev', label: t('editorial.posts.revision') },
            { key: 'state', label: t('editorial.posts.state') },
            { key: 'author', label: t('editorial.posts.author') },
            { key: 'kind', label: t('editorial.posts.kind') },
            { key: 'created', label: t('editorial.posts.created') },
          ]}
          rows={rows.map((p) => ({
            key: `${p.id}-${p.revision}`,
            open: true,
            dim: states[p.state]?.dim ?? false,
            cells: [
              <Cluster key="d">
                {dayMonth(p.day)}
                {p.state === 'published' && p.message_id != null && <Badge tone="ok" aria-label={t('editorial.posts.messageN', { id: p.message_id })}>#{p.message_id}</Badge>}
              </Cluster>,
              t('editorial.posts.revN', { n: p.revision }),
              <Cluster key="s">
                <Badge tone={states[p.state]?.tone}>{stateLabel(p)}</Badge>
                {p.removable && <span className={styles.above}><WithdrawButton post={p} rubric={rubric} /></span>}
              </Cluster>,
              p.author,
              <Cluster key="k">
                <Badge tone={p.test ? 'lav' : 'neutral'}>{t(p.test ? 'editorial.kind.test' : 'editorial.kind.draft')}</Badge>
                <Writer post={p} />
              </Cluster>,
              <Button key="open" variant="row" onClick={() => setOpen(p)}>{dateTime(p.created_at)}</Button>,
            ],
          }))}
        />
      )}
      <Sheet open={open !== null} onOpenChange={(next) => !next && setOpen(null)} title={open ? t('editorial.post.title', { rev: open.revision, day: open.day }) : ''}
        closeLabel={t('editorial.post.close')} size="narrow">
        {open && (
          <div className={styles.post}>
            <p className={styles.meta}>
              <Badge tone={states[open.state]?.tone}>{stateLabel(open)}</Badge>{' '}
              <Badge tone={open.test ? 'lav' : 'neutral'}>{t(open.test ? 'editorial.kind.test' : 'editorial.kind.draft')}</Badge>{' '}
              <Writer post={open} />
            </p>
            <p className={styles.meta}>{t('editorial.post.by', { author: open.author, date: dateTime(open.created_at) })}</p>
            {open.message_id != null && <p className={styles.meta}>{t('editorial.post.message', { id: open.message_id })}</p>}
            {open.reason != null && <p role="alert" className={styles.warn}>{t(`editorial.reason.${open.reason}`)}</p>}
            {open.removable && <div><WithdrawButton key={`${open.id}-${open.revision}`} post={open} rubric={rubric} /></div>}
            <p className={styles.caption}>{open.caption || t('editorial.post.emptyCaption')}</p>
          </div>
        )}
      </Sheet>
    </Panel>
  );
}
