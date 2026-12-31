import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge } from '@anime-hub/ui';
import { Cluster } from '../../../shared/Cluster';
import styles from '../Editorial.module.css';
import { Quote } from '../memory/Quote';
import type { EditorialPost } from '../useEditorial';
import { toneOf, usePostLabels, Writer } from './labels';
import { PostActions } from './PostActions';

/** Выпуск целиком: состояние, что с ним можно сделать, текст и реакция маскота. */
export function PostCard({ post }: { post: EditorialPost }) {
  const { t } = useTranslation('admin');
  const { dateTime } = useFormat();
  const label = usePostLabels();
  return (
    <div className={styles.post}>
      <p className={styles.meta}>
        <Badge tone={toneOf(post)}>{label.state(post)}</Badge>{' '}
        <Badge tone={post.test ? 'lav' : 'neutral'}>{t(post.test ? 'editorial.kind.test' : 'editorial.kind.draft')}</Badge>{' '}
        <Writer post={post} />
      </p>
      <p className={styles.meta}>{label.rubric(post)}</p>
      <p className={styles.meta}>{t('editorial.post.by', { author: post.author, date: dateTime(post.created_at) })}</p>
      {post.message_id != null && <p className={styles.meta}>{t('editorial.post.message', { id: post.message_id })}</p>}
      {post.reason != null && <p role="alert" className={styles.warn}>{t(`editorial.reason.${post.reason}`)}</p>}
      {post.removal === 'refused' && <p role="alert" className={styles.warn}>{t('editorial.remove.refused')}</p>}
      {(post.publishable || post.removable || post.deletable) && <Cluster><PostActions post={post} rubric={post.rubric ?? undefined} full /></Cluster>}
      <p className={styles.caption}>{post.caption || t('editorial.post.emptyCaption')}</p>
      {post.reaction && <Quote reaction={post.reaction} />}
      {post.verdict && <p className={styles.hint}>{t(post.reaction ? 'editorial.verdict.yes' : post.verdict.score < post.verdict.needed ? 'editorial.verdict.no' : 'editorial.verdict.silent', { score: post.verdict.score, needed: post.verdict.needed })} {post.verdict.why}</p>}
    </div>
  );
}
