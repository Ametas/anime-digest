import { useFormat, useTranslation } from '@anime-hub/i18n';
import { AutoHeight, Badge, Button, Carousel, ChevronRightIcon, ExternalLink, OverlayButton, useRise } from '@anime-hub/ui';
import { useState } from 'react';
import { TitleTile } from '../diary';
import { MascotSign } from '../look';
import type { ChannelPost } from './hooks';
import styles from './Channel.module.css';

/** Длиннее этого текст показываем началом: лента остаётся лентой, а не стеной текста. */
const LONG = 420;

function start(text: string) {
  const cut = text.slice(0, LONG);
  return `${cut.slice(0, Math.max(cut.lastIndexOf(' '), LONG / 2)).trimEnd()}…`;
}

interface Props {
  post: ChannelPost;
  /** Подпись вместо рубрики. */
  label?: string;
  /** Карточка целиком открывает список тайтлов выпуска. */
  onOpen?: () => void;
}

/**
 * Пост паблика: чей голос, рубрика, текст, тайтлы и ссылка на Telegram. Тайтлы — слайдер обложек: на широкой карточке справа от текста, на узкой под ним.
 * Тот же вид у утреннего дайджеста (`label`, `onOpen`).
 */
export function PostCard({ post, label, onOpen }: Props) {
  const { t } = useTranslation('site');
  const { dateTime } = useFormat();
  const rise = useRise();
  const [open, setOpen] = useState(false);
  const long = post.text.length > LONG;
  const topic = label ?? (post.rubric ? t(`home.news.rubrics.${post.rubric}`) : null);
  return (
    <article {...rise} className={onOpen ? `${styles.post} ${styles.opens}` : styles.post} data-snow data-glass>
      <header className={styles.head}>
        {post.author ? <MascotSign id={post.author} /> : <b>{t('home.news.team')}</b>}
        <p className={styles.meta}>
          {topic && <Badge tone="lav">{topic}</Badge>}
          <time dateTime={post.posted_at}>{dateTime(post.posted_at)}</time>
        </p>
      </header>
      <div className={styles.body}>
        <div className={styles.words}>
          {post.title && <h4 className={styles.title}>{post.title}</h4>}
          <AutoHeight><p className={styles.text}>{long && !open ? start(post.text) : post.text}</p></AutoHeight>
          {post.reaction && (
            <figure className={styles.quote}>
              <blockquote>{post.reaction.text}</blockquote>
              <figcaption><MascotSign id={post.reaction.author} compact /></figcaption>
            </figure>
          )}
        </div>
        {post.titles.length > 0 && (
          <Carousel className={styles.titles} label={t('home.news.titles')} prevLabel={t('diary.strip.prev')} nextLabel={t('diary.strip.next')}>
            {post.titles.map((title) => <TitleTile key={title.id} title={title} />)}
          </Carousel>
        )}
        <footer className={styles.foot}>
          {/* видимая подсказка; нажимается вся карточка (кнопка выше) */}
          {onOpen && <span className={styles.hint} aria-hidden="true">{t('home.issue.open')}<ChevronRightIcon /></span>}
          {long && <Button size="sm" aria-expanded={open} onClick={() => setOpen(!open)}>{t(open ? 'home.news.less' : 'home.news.more')}</Button>}
          <ExternalLink href={post.url} className={styles.link}>{t('home.news.telegram')}</ExternalLink>
        </footer>
      </div>
      {onOpen && <OverlayButton aria-label={t('home.issue.open')} aria-haspopup="dialog" onClick={onOpen} />}
    </article>
  );
}
