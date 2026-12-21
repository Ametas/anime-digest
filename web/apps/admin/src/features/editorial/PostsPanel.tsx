import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, DataTable, EmptyState, Panel, Sheet, SkeletonRows } from '@anime-hub/ui';
import { useMemo, useState } from 'react';
import { Cluster } from '../../shared/Cluster';
import styles from './Editorial.module.css';
import { type EditorialPost, type EditorialState, useEditorial } from './useEditorial';

/** Тон плашки состояния: зелёный у опубликованного, предупреждение у ожидания и неуверенности, красный у отказа и ошибки. */
const TONE: Record<EditorialState, 'ok' | 'warn' | 'bad' | 'off' | 'neutral' | 'lav'> = {
  queued: 'neutral', preparing: 'neutral', ready: 'lav', testing: 'lav', tested: 'lav',
  reviewing: 'warn', waiting: 'warn', approved: 'ok', publishing: 'lav', published: 'ok',
  failed: 'bad', uncertain: 'warn', rejected: 'bad', superseded: 'off',
};

const isActive = (state: EditorialState) => state !== 'superseded' && state !== 'rejected';

/** История публикаций: все версии выпусков, предыдущие помечены `superseded`; строка открывает просмотр текста версии. */
export function PostsPanel() {
  const { t } = useTranslation('admin');
  const { dateTime, dayMonth } = useFormat();
  const q = useEditorial();
  const [open, setOpen] = useState<EditorialPost | null>(null);
  const posts = useMemo(() => [...(q.data?.posts ?? [])].sort((a, b) => b.created_at.localeCompare(a.created_at) || b.id - a.id), [q.data?.posts]);
  const stateLabel = (s: EditorialState) => t(`editorial.state.${s}`);
  return (
    <Panel title={t('editorial.posts.title')} aside={q.data ? t('editorial.posts.count', { n: q.data.posts.length }) : undefined} flow>
      <p className={styles.hint}>{t('editorial.posts.hint')}</p>
      {q.isPending && <SkeletonRows rows={4} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('editorial.error')}</p>}
      {q.data && posts.length === 0 && <EmptyState title={t('editorial.posts.empty')} />}
      {q.data && posts.length > 0 && (
        <DataTable
          aria-label={t('editorial.posts.title')}
          minWidth={760}
          columns={[
            { key: 'day', label: t('editorial.posts.day') },
            { key: 'rev', label: t('editorial.posts.revision') },
            { key: 'state', label: t('editorial.posts.state') },
            { key: 'author', label: t('editorial.posts.author') },
            { key: 'kind', label: t('editorial.posts.kind') },
            { key: 'created', label: t('editorial.posts.created') },
          ]}
          rows={posts.map((p) => ({
            key: `${p.id}-${p.revision}`,
            open: true,
            dim: !isActive(p.state),
            cells: [
              <Cluster key="d">
                {dayMonth(p.day)}
                {p.state === 'published' && p.message_id != null && <Badge tone="ok" aria-label={t('editorial.posts.messageN', { id: p.message_id })}>#{p.message_id}</Badge>}
              </Cluster>,
                t('editorial.posts.revN', { n: p.revision }),
              <Badge key="s" tone={TONE[p.state]}>{stateLabel(p.state)}</Badge>,
              p.author,
              <Cluster key="k">
                <Badge tone={p.test ? 'lav' : 'neutral'}>{t(p.test ? 'editorial.kind.test' : 'editorial.kind.draft')}</Badge>
                <Badge tone={p.generated ? 'ok' : 'off'}>{t(p.generated ? 'editorial.kind.generated' : 'editorial.kind.template')}</Badge>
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
              <Badge tone={TONE[open.state]}>{stateLabel(open.state)}</Badge>{' '}
              <Badge tone={open.test ? 'lav' : 'neutral'}>{t(open.test ? 'editorial.kind.test' : 'editorial.kind.draft')}</Badge>{' '}
              <Badge tone={open.generated ? 'ok' : 'off'}>{t(open.generated ? 'editorial.kind.generated' : 'editorial.kind.template')}</Badge>
            </p>
            <p className={styles.meta}>{t('editorial.post.by', { author: open.author, date: dateTime(open.created_at) })}</p>
            {open.message_id != null && <p className={styles.meta}>{t('editorial.post.message', { id: open.message_id })}</p>}
            <p className={styles.caption}>{open.caption || t('editorial.post.emptyCaption')}</p>
          </div>
        )}
      </Sheet>
    </Panel>
  );
}
