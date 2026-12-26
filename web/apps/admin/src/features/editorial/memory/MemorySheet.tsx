import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, EmptyState, Sheet, SkeletonRows, toast } from '@anime-hub/ui';
import { Cluster } from '../../../shared/Cluster';
import styles from './Memory.module.css';
import { Quote } from './Quote';
import type { Channel } from '../useEditorial';
import { type MascotMemory, type RememberedPost, useForget, useMemory } from './useMemory';

/** Что маскоты помнят о канале и сколько это добавит к запросу модели. Лишний пост можно забыть, не удаляя. */
export function MemorySheet({ channel, open, onOpenChange }: { channel: Channel; open: boolean; onOpenChange: (open: boolean) => void }) {
  const { t } = useTranslation('admin');
  const q = useMemory(channel, open);
  return (
    <Sheet open={open} onOpenChange={onOpenChange} title={t('editorial.memory.title')} closeLabel={t('editorial.memory.close')}>
      {q.isPending && <SkeletonRows rows={6} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('editorial.error')}</p>}
      {q.data && <Memory channel={channel} memory={q.data} />}
    </Sheet>
  );
}

function Memory({ channel, memory }: { channel: Channel; memory: MascotMemory }) {
  const { t } = useTranslation('admin');
  return (
    <div className={styles.memory}>
      <p className={styles.hint}>{t('editorial.memory.hint', { count: memory.days })}</p>
      <p className={styles.hint}>{t('editorial.memory.answers', { n: memory.answers, limit: memory.answers_limit })}</p>
      <section className={styles.part}>
        <h3>{t('editorial.memory.mascots')}</h3>
        <ul className={styles.mascots}>
          {memory.mascots.map((m) => {
            const next = memory.posts.find((p) => p.message_id === m.next);
            return (
              <li key={m.mascot} className={styles.card} aria-label={t(`editorial.memory.names.${m.mascot}`)}>
                <Cluster><strong>{t(`editorial.memory.names.${m.mascot}`)}</strong><Badge>{t('editorial.memory.size', { n: m.size })}</Badge></Cluster>
                <p>{next ? t('editorial.memory.next', { name: t(`editorial.memory.names.${next.author}`), topic: next.topic }) : t('editorial.memory.noNext')}</p>
                <Lines title={t('editorial.memory.remarks')} lines={m.remarks} />
                <Lines title={t('editorial.memory.reactions')} lines={m.reactions} />
              </li>
            );
          })}
        </ul>
      </section>
      <section className={styles.part}>
        <h3>{t('editorial.memory.posts')}</h3>
        {memory.posts.length === 0 && <EmptyState title={t('editorial.memory.empty')} />}
        <ul className={styles.posts}>{memory.posts.map((p) => <Remembered key={p.message_id} channel={channel} post={p} />)}</ul>
      </section>
    </div>
  );
}

function Lines({ title, lines }: { title: string; lines: string[] }) {
  if (lines.length === 0) return null;
  return <div className={styles.lines}><span>{title}</span><ul>{lines.map((line) => <li key={line}>{line}</li>)}</ul></div>;
}

function Remembered({ channel, post }: { channel: Channel; post: RememberedPost }) {
  const { t } = useTranslation('admin');
  const { dayMonth } = useFormat();
  const forget = useForget(channel);
  const name = t(`editorial.memory.names.${post.author}`);
  const label = { name, topic: post.topic, id: post.message_id };
  return (
    <li className={styles.card} data-off={post.forgotten || undefined}>
      <Cluster>
        <strong>{name}</strong><span>{post.topic}</span><span>{dayMonth(post.day)}</span>
        {post.forgotten && <Badge tone="off">{t('editorial.memory.forgotten')}</Badge>}
        {post.answered_by && <Badge tone="lav">{t('editorial.memory.answeredBy', { name: t(`editorial.memory.names.${post.answered_by}`) })}</Badge>}
      </Cluster>
      <p className={styles.text}>{post.text}</p>
      {post.reaction && <Quote reaction={post.reaction} />}
      <Button size="sm" loading={forget.isPending} aria-label={t(post.forgotten ? 'editorial.memory.recallLabel' : 'editorial.memory.forgetLabel', label)}
        onClick={() => forget.mutate({ message_id: post.message_id, forgotten: !post.forgotten }, { onError: () => toast.error(t('editorial.error')) })}>
        {t(post.forgotten ? 'editorial.memory.recall' : 'editorial.memory.forget')}
      </Button>
    </li>
  );
}
