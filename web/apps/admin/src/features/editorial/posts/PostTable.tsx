import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, DataTable, Dot } from '@anime-hub/ui';
import { Cluster } from '../../../shared/Cluster';
import styles from '../Editorial.module.css';
import { dotOf, states } from '../states';
import type { EditorialPost } from '../useEditorial';
import { postKey, usePostLabels, Writer } from './labels';
import { PostActions } from './PostActions';

/** Выпуски строками: день, рубрика, что с ним и чей текст. Строка открывает выпуск целиком. */
export function PostTable({ posts, selected, onOpen }: { posts: readonly EditorialPost[]; selected: string | null; onOpen: (post: EditorialPost) => void }) {
  const { t } = useTranslation('admin');
  const { dayMonth } = useFormat();
  const label = usePostLabels();
  return (
    <DataTable
      aria-label={t('editorial.posts.title')}
      minWidth={640}
      columns={[
        { key: 'day', label: t('editorial.posts.day') },
        { key: 'rubric', label: t('editorial.rubric') },
        { key: 'state', label: t('editorial.posts.state') },
        { key: 'author', label: t('editorial.posts.author') },
      ]}
      rows={posts.map((p) => ({
        key: postKey(p),
        open: true,
        dim: p.deleted || (states[p.state]?.dim ?? false),
        cells: [
          dayMonth(p.day),
          <Cluster key="r">
            <Button variant="row" aria-current={selected === postKey(p) ? 'true' : undefined} onClick={() => onOpen(p)}>{label.rubric(p)}</Button>
            {p.test && <Badge tone="lav">{t('editorial.kind.test')}</Badge>}
            {p.revision > 1 && <span className={styles.hint}>{t('editorial.posts.revN', { n: p.revision })}</span>}
          </Cluster>,
          <Cluster key="s">
            <span className={styles.state}><Dot {...dotOf(p.deleted ? 'superseded' : p.state)} />{label.state(p)}</span>
            {p.removable && <span className={styles.above}><PostActions post={p} rubric={p.rubric ?? undefined} /></span>}
          </Cluster>,
          <Cluster key="a">{p.author}<Writer post={p} /></Cluster>,
        ],
      }))}
    />
  );
}
