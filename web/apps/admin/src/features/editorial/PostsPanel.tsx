import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, DataTable, EmptyState, Panel, Segmented, Sheet, SkeletonRows, Switch } from '@anime-hub/ui';
import { useState } from 'react';
import { Cluster } from '../../shared/Cluster';
import styles from './Editorial.module.css';
import { states } from './states';
import { type EditorialPost, type Rubric, useWholeHistory } from './useEditorial';
import { Quote } from './memory/Quote';
import { PostActions } from './PostActions';

/** Чей текст: название модели, пока она пишет и когда написала; «шаблон», если модели нет или она не ответила. */
function Writer({ post }: { post: EditorialPost }) {
  const { t } = useTranslation('admin');
  const pending = post.state === 'queued' || post.state === 'preparing';
  if (post.model && (post.generated || pending)) return <Badge tone={post.generated ? 'ok' : 'neutral'}>{post.model}</Badge>;
  if (pending) return <Badge tone="off">{t('editorial.kind.template')}</Badge>;
  return <Badge tone={post.generated ? 'ok' : 'off'}>{t(post.generated ? 'editorial.kind.generated' : post.model ? 'editorial.kind.silent' : 'editorial.kind.template')}</Badge>;
}

/** Номера дайджеста и рубрик независимы, поэтому одного id мало. */
const same = (a: EditorialPost, b: EditorialPost) => a.id === b.id && a.revision === b.revision && a.rubric === b.rubric;

const tone = (p: EditorialPost) => (p.deleted || p.removal === 'asked' ? 'off' : states[p.state]?.tone);

/** История выпусков: выбранной рубрики (`posts`) или всего канала. Без `rubric` — утренний дайджест: он лежит в общей истории. */
export function PostsPanel({ posts: own = [], rubric }: { posts?: EditorialPost[]; rubric?: Rubric }) {
  const { t } = useTranslation('admin');
  const { dateTime, dayMonth } = useFormat();
  const [queueOnly, setQueueOnly] = useState(false);
  const [scope, setScope] = useState<'rubric' | 'channel'>('rubric');
  const whole = scope === 'channel';
  const shared = whole || !rubric;
  const history = useWholeHistory(shared);
  const all = history.data ?? [];
  const posts = whole ? all : rubric ? own : all.filter((p) => !p.rubric);
  const rubricLabel = (p: EditorialPost) => t(p.rubric ? `editorial.rubrics.${p.rubric}` : 'editorial.posts.digest');
  const rows = queueOnly ? posts.filter((post) => states[post.state]?.poll != null) : posts;
  const [selected, setOpen] = useState<EditorialPost | null>(null);
  const open = posts.find((p) => selected && same(p, selected)) ?? selected;
  const stateLabel = (p: EditorialPost) => {
    if (p.deleted) return t('editorial.remove.gone');
    if (p.removal === 'asked') return t('editorial.remove.asked');
    if (p.reason === 'withdrawn') return t('editorial.withdraw.state');
    if (p.state === 'preparing' && p.model) return t('editorial.posts.writing', { n: p.elapsed ?? 0 });
    return t(`editorial.state.${p.state}`);
  };
  return (
    <Panel title={t('editorial.posts.title')} aside={t('editorial.posts.count', { n: rows.length })} flow>
      <p className={styles.hint}>{t('editorial.posts.hint')}</p>
      <div className={styles.filters}>
        <Segmented size="sm" aria-label={t('editorial.posts.scope')} value={scope} onValueChange={setScope}
          options={[{ value: 'rubric', label: t('editorial.posts.thisRubric') }, { value: 'channel', label: t('editorial.posts.wholeChannel') }]} />
        <Cluster>
          <Switch aria-label={t('editorial.posts.queue')} checked={queueOnly} onCheckedChange={setQueueOnly} />
          {t('editorial.posts.queue')}
        </Cluster>
      </div>
      {shared && history.isPending && <SkeletonRows rows={5} aria-label={t('common.loading')} />}
      {shared && history.isError && <p role="alert">{t('editorial.error')}</p>}
      {!(shared && !history.data) && rows.length === 0 && <EmptyState title={t(queueOnly ? 'editorial.posts.noTasks' : 'editorial.posts.empty')} />}
      {rows.length > 0 && (
        <DataTable
          aria-label={t('editorial.posts.title')}
          minWidth={whole ? 1040 : 860}
          columns={[
            { key: 'day', label: t('editorial.posts.day') },
            ...(whole ? [{ key: 'rubric', label: t('editorial.rubric') }] : []),
            { key: 'rev', label: t('editorial.posts.revision') },
            { key: 'state', label: t('editorial.posts.state') },
            { key: 'author', label: t('editorial.posts.author') },
            { key: 'kind', label: t('editorial.posts.kind') },
            { key: 'created', label: t('editorial.posts.created') },
          ]}
          rows={rows.map((p) => ({
            key: `${p.rubric ?? 'digest'}-${p.id}-${p.revision}`,
            open: true,
            dim: p.deleted || (states[p.state]?.dim ?? false),
            cells: [
              <Cluster key="d">
                {dayMonth(p.day)}
                {p.state === 'published' && p.message_id != null && <Badge tone="ok" aria-label={t('editorial.posts.messageN', { id: p.message_id })}>#{p.message_id}</Badge>}
              </Cluster>,
              ...(whole ? [rubricLabel(p)] : []),
              t('editorial.posts.revN', { n: p.revision }),
              <Cluster key="s">
                <Badge tone={tone(p)}>{stateLabel(p)}</Badge>
                {p.removable && <span className={styles.above}><PostActions post={p} rubric={p.rubric ?? rubric} /></span>}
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
              <Badge tone={tone(open)}>{stateLabel(open)}</Badge>{' '}
              <Badge tone={open.test ? 'lav' : 'neutral'}>{t(open.test ? 'editorial.kind.test' : 'editorial.kind.draft')}</Badge>{' '}
              <Writer post={open} />
            </p>
            <p className={styles.meta}>{rubricLabel(open)}</p>
            <p className={styles.meta}>{t('editorial.post.by', { author: open.author, date: dateTime(open.created_at) })}</p>
            {open.message_id != null && <p className={styles.meta}>{t('editorial.post.message', { id: open.message_id })}</p>}
            {open.reason != null && <p role="alert" className={styles.warn}>{t(`editorial.reason.${open.reason}`)}</p>}
            {open.removal === 'refused' && <p role="alert" className={styles.warn}>{t('editorial.remove.refused')}</p>}
            {(open.removable || open.deletable) && <Cluster><PostActions key={`${open.id}-${open.revision}`} post={open} rubric={open.rubric ?? rubric} full /></Cluster>}
            <p className={styles.caption}>{open.caption || t('editorial.post.emptyCaption')}</p>
            {open.reaction && <Quote reaction={open.reaction} />}
            {open.verdict && <p className={styles.hint}>{t(open.reaction ? 'editorial.verdict.yes' : open.verdict.score < open.verdict.needed ? 'editorial.verdict.no' : 'editorial.verdict.silent', { score: open.verdict.score, needed: open.verdict.needed })} {open.verdict.why}</p>}
          </div>
        )}
      </Sheet>
    </Panel>
  );
}
