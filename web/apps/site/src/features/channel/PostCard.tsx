import { useFormat, useTranslation } from '@anime-hub/i18n';
import { AutoHeight, Badge, Button, ExternalLink } from '@anime-hub/ui';
import { useState } from 'react';
import { TitleCover, useOpenTitle } from '../diary';
import type { ChannelPost } from './hooks';
import styles from './Channel.module.css';

/** Длиннее этого текст показываем началом: лента остаётся лентой, а не стеной текста. */
const LONG = 420;

function start(text: string) {
  const cut = text.slice(0, LONG);
  return `${cut.slice(0, Math.max(cut.lastIndexOf(' '), LONG / 2)).trimEnd()}…`;
}

/** Пост паблика: чей голос, рубрика, текст, тайтлы и ссылка на Telegram. Тот же вид у утреннего дайджеста (`label`). */
export function PostCard({ post, label }: { post: ChannelPost; /** Подпись вместо рубрики. */ label?: string }) {
  const { t } = useTranslation('site');
  const { dateTime } = useFormat();
  const { openTitle } = useOpenTitle();
  const [open, setOpen] = useState(false);
  const long = post.text.length > LONG;
  const by = post.author ? t(`look.mascot.names.${post.author}`) : t('home.news.team');
  const topic = label ?? (post.rubric ? t(`home.news.rubrics.${post.rubric}`) : null);
  return (
    <article className={styles.post} data-snow>
      <p className={styles.meta}>
        {topic && <Badge tone="lav">{topic}</Badge>}
        <span>{by}</span>
        <time dateTime={post.posted_at}>{dateTime(post.posted_at)}</time>
      </p>
      {post.title && <h4 className={styles.title}>{post.title}</h4>}
      <AutoHeight><p className={styles.text}>{long && !open ? start(post.text) : post.text}</p></AutoHeight>
      {post.reaction && (
        <figure className={styles.quote}>
          <blockquote>{post.reaction.text}</blockquote>
          <figcaption>— {t(`look.mascot.names.${post.reaction.author}`)}</figcaption>
        </figure>
      )}
      {post.titles.length > 0 && (
        <ul className={styles.titles}>
          {post.titles.map((title) => (
            <li key={title.id}>
              <TitleCover title={title} bare compact />
              <Button variant="row" className={styles.name} title={title.name} onClick={() => openTitle(title.id)}>{title.name}</Button>
            </li>
          ))}
        </ul>
      )}
      <footer className={styles.foot}>
        {long && <Button size="sm" aria-expanded={open} onClick={() => setOpen(!open)}>{t(open ? 'home.news.less' : 'home.news.more')}</Button>}
        <ExternalLink href={post.url} className={styles.link}>{t('home.news.telegram')}</ExternalLink>
      </footer>
    </article>
  );
}
