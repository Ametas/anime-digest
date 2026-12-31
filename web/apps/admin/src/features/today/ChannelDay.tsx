import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, Dot, Panel, SkeletonRows } from '@anime-hub/ui';
import { Link, useNavigate } from 'react-router';
import { dotOf, type EditorialPost, paused, postKey, postPath, rubricLabel, rubricPath, todaySlots, toClock, usePostLabels, useSchedule, useWholeHistory } from '../editorial';
import styles from './Today.module.css';

/** Слот дня: пока выпуска нет, строка ведёт в рубрику, потом — в сам выпуск. */
function Slot({ minute, code, post }: { minute: number; code: ReturnType<typeof todaySlots>[number]['code']; post?: EditorialPost }) {
  const { t } = useTranslation('admin');
  const navigate = useNavigate();
  const label = usePostLabels();
  return (
    <li className={styles.slot} data-done={post?.state === 'published' || undefined}>
      <time>{toClock(minute)}</time>
      <Dot {...dotOf(post?.state)} />
      <Button variant="row" onClick={() => void navigate(post ? postPath(post) : rubricPath(code))}>{rubricLabel(t, code)}</Button>
      <span key={post ? postKey(post) + post.state : ''} data-appear>{post ? label.state(post) : t('today.planned')}</span>
    </li>
  );
}

/** Сегодняшний план канала по времени: что вышло, что готовится прямо сейчас и что ещё впереди. */
export function ChannelDay({ channel }: { channel: 'anime' | 'manga' }) {
  const { t } = useTranslation('admin');
  const { dayMonth } = useFormat();
  const q = useSchedule(channel);
  const posts = useWholeHistory(true).data ?? [];
  const slots = q.data ? todaySlots(q.data) : [];
  const stop = q.data && paused(q.data.plan, q.data.today) ? q.data.plan.paused_until : null;
  return (
    <Panel title={t(`today.channel.${channel}`)} aside={<Link to={channel === 'manga' ? '/channel?ch=manga' : '/channel'}>{t('today.week')}</Link>}>
      {q.isPending && <SkeletonRows rows={3} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('editorial.error')}</p>}
      {stop && <p className={styles.warn} role="status">{t('editorial.plan.paused', { day: dayMonth(stop) })}</p>}
      {q.data && !stop && slots.length === 0 && <p className={styles.hint}>{t('today.quiet')}</p>}
      {slots.length > 0 && (
        <ol className={styles.day}>
          {slots.map((s) => <Slot key={s.code} minute={s.minute} code={s.code} post={posts.find((p) => !p.test && p.day === q.data!.today && (p.rubric ?? 'digest') === s.code)} />)}
        </ol>
      )}
    </Panel>
  );
}
