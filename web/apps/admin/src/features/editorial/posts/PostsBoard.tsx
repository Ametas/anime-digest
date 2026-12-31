import { useTranslation } from '@anime-hub/i18n';
import { EmptyState, Panel, Segmented, Select, Sheet, SkeletonRows } from '@anime-hub/ui';
import { useState } from 'react';
import { useSearchParams } from 'react-router';
import { Aside, Split, useWide } from '../../../shared/Split';
import styles from '../Editorial.module.css';
import { channelOf, type Code, DIGEST, rubricOptions } from '../rubrics';
import { states } from '../states';
import { type Channel, type EditorialPost, type Rubric, useEditorial, useWholeHistory } from '../useEditorial';
import { postKey } from './labels';
import { PostCard } from './PostCard';
import { PostTable } from './PostTable';

const VIEWS = ['all', 'queue', 'published', 'tests'] as const;
type View = (typeof VIEWS)[number];
const ALL = 'all';

const fits: Record<View, (p: EditorialPost) => boolean> = {
  all: () => true,
  queue: (p) => states[p.state]?.poll != null,
  published: (p) => p.state === 'published',
  tests: (p) => p.test,
};

/** У рубрики своя история, она глубже общей; дайджест лежит только в общей. */
function usePosts(channel: Channel, code: Code | null) {
  const own = code !== null && code !== DIGEST;
  const whole = useWholeHistory(!own);
  const rubric = useEditorial((own ? code : 'binge') as Rubric, own);
  const q = own ? rubric : whole;
  const posts = own ? rubric.data?.posts : whole.data?.filter((p) => (code === DIGEST ? !p.rubric : channelOf(p.rubric) === channel));
  return { posts, isPending: q.isPending, isError: q.isError };
}

/** Выпуски канала или одной рубрики (`only`) с отбором. Открытый выпуск — в адресе (`?post=`): рядом со списком или в шторке, где тесно. */
export function PostsBoard({ channel, only }: { channel: Channel; only?: Code }) {
  const { t } = useTranslation('admin');
  const wide = useWide() && !only;
  const [params, setParams] = useSearchParams();
  const [view, setView] = useState<View>('all');
  const [picked, setPicked] = useState<Code | typeof ALL>(ALL);
  const code = only ?? (picked === ALL ? null : picked);
  const { posts, isPending, isError } = usePosts(channel, code);
  const rows = (posts ?? []).filter(fits[view]);
  const key = params.get('post');
  const open = posts?.find((p) => postKey(p) === key);
  const show = (post: EditorialPost | null) => setParams((old) => {
    if (post) old.set('post', postKey(post));
    else old.delete('post');
    return old;
  }, { replace: true });
  const title = open && t('editorial.post.title', { rev: open.revision, day: open.day });
  const table = (
    <Panel title={t('editorial.posts.title')} aside={posts && t('editorial.posts.count', { n: rows.length })} flow>
      <div className={styles.filters}>
        <Segmented size="sm" aria-label={t('editorial.posts.view.label')} value={view} onValueChange={setView}
          options={VIEWS.map((value) => ({ value, label: t(`editorial.posts.view.${value}`) }))} />
        {!only && <Select label={t('editorial.rubric')} hideLabel value={picked} onValueChange={(v) => setPicked(v as Code)}
          options={[{ value: ALL, label: t('editorial.posts.allRubrics') }, ...rubricOptions(t).filter((r) => r.channel === channel)]} />}
      </div>
      {isPending && <SkeletonRows rows={5} aria-label={t('common.loading')} />}
      {isError && <p role="alert">{t('editorial.error')}</p>}
      {posts && rows.length === 0 && <EmptyState title={t(view === 'queue' ? 'editorial.posts.noTasks' : 'editorial.posts.empty')} />}
      {rows.length > 0 && <PostTable posts={rows} selected={key} onOpen={show} />}
    </Panel>
  );
  if (!wide) {
    return (
      <>
        {table}
        <Sheet open={open !== undefined} onOpenChange={(next) => !next && show(null)} title={title ?? ''} closeLabel={t('editorial.post.close')} size="narrow">
          {open && <PostCard key={postKey(open)} post={open} />}
        </Sheet>
      </>
    );
  }
  return (
    <Split kind="side">
      {table}
      <Aside id={open ? postKey(open) : ''}>
        {open ? <Panel title={title}><PostCard post={open} /></Panel> : <EmptyState title={t('editorial.posts.pick')}>{t('editorial.posts.pickHint')}</EmptyState>}
      </Aside>
    </Split>
  );
}
