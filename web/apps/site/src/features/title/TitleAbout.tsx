import { useTranslation } from '@anime-hub/i18n';
import type { components } from '@anime-hub/api/site';
import { Badge, Button, ExternalLink } from '@anime-hub/ui';
import { useState } from 'react';
import { ShareTitle, TitleFriends } from '../friends';
import { LevelBars, ReadOn, TagBadges } from '../diary';
import { mediaOf, wordsFor } from '../media';
import styles from './TitleScreen.module.css';

type Card = components['schemas']['TitleCard'];

/** Описание, свёрнутое до нескольких строк, с кнопкой «Читать полностью». */
function About({ text }: { text: string }) {
  const { t } = useTranslation('site');
  const [open, setOpen] = useState(false);
  return (
    <section className={styles.sec} aria-label={t('titlePage.about')}>
      <h2>{t('titlePage.about')}</h2>
      <p className={open ? styles.desc : `${styles.desc} ${styles.clip}`} id="title-desc">{text}</p>
      <Button variant="link" size="sm" className={styles.more} aria-expanded={open} aria-controls="title-desc" onClick={() => setOpen((v) => !v)}>
        {open ? t('titlePage.less') : t('titlePage.more')}
      </Button>
    </section>
  );
}

/** Подробности сбоку: показ, длительность серии, возрастной рейтинг, источники данных и ссылки на страницы тайтла у них. */
function Details({ card }: { card: Card }) {
  const { t, i18n } = useTranslation('site');
  const { title } = card;
  const context = wordsFor(mediaOf(title));
  const aired = title.aired_on ? new Intl.DateTimeFormat(i18n.language, { month: 'long', year: 'numeric', timeZone: 'UTC' }).format(new Date(title.aired_on)) : null;
  const rows = [
    { key: 'status', label: t('titlePage.details.status'), value: t(`titlePage.status.${title.release_status}`, { context, defaultValue: title.release_status }) },
    aired ? { key: 'aired', label: t('titlePage.details.aired', { context }), value: aired } : null,
    title.latest_chapter ? { key: 'chapter', label: t('titlePage.details.latestChapter'), value: t('titlePage.details.latestChapterValue', { number: title.latest_chapter.number, date: new Intl.DateTimeFormat(i18n.language, { day: 'numeric', month: 'long' }).format(new Date(title.latest_chapter.at)) }) } : null,
    title.duration_min ? { key: 'dur', label: t('titlePage.details.duration'), value: t('titlePage.details.minutes', { count: title.duration_min }) } : null,
    title.age_rating ? { key: 'age', label: t('titlePage.details.age'), value: t(`titlePage.age.${title.age_rating}`, { defaultValue: title.age_rating }) } : null,
    title.sources.length > 0 ? { key: 'src', label: t('titlePage.details.sources'), value: title.sources.map((s) => s.name).join(' · ') } : null,
  ].filter((x) => x !== null);
  return (
    <section className={styles.sec} aria-label={t('titlePage.details.label')}>
      <h2>{t('titlePage.details.label')}</h2>
      <dl className={styles.kv}>
        {rows.map((r) => <div key={r.key}><dt>{r.label}</dt><dd>{r.value}</dd></div>)}
      </dl>
      {title.links.length > 0 && (
        <div className={styles.badges}>
          {title.links.map((l) => <Badge key={l.provider}><ExternalLink href={l.url}>{t(`titlePage.provider.${l.provider}`, { defaultValue: l.provider })}</ExternalLink></Badge>)}
        </div>
      )}
    </section>
  );
}

/** Середина страницы: слева описание, жанры и темы, уровни; справа подробности и друзья. */
export function TitleAbout({ card, guest }: { card: Card; guest: boolean }) {
  const { t } = useTranslation('site');
  const { title } = card;
  return (
    <div className={styles.grid}>
      <div className={styles.main}>
        {title.description && <About text={title.description} />}
        <ReadOn sources={title.adapted_from} heading="h2" className={styles.sec} />
        {(title.genres.length > 0 || card.tags.length > 0) && (
          <section className={styles.sec} aria-label={t('titlePage.genres')}>
            <h2>{t('titlePage.genres')}</h2>
            {title.genres.length > 0 && <div className={styles.badges}>{title.genres.map((g) => <Badge key={g} tone="lav">{g}</Badge>)}</div>}
            <TagBadges card={card} />
          </section>
        )}
        {card.levels.length > 0 && (
          <section className={styles.sec} aria-label={t('titlePage.levels')}>
            <h2>{t('titlePage.levels')}</h2>
            <LevelBars card={card} />
          </section>
        )}
      </div>
      <aside className={styles.side}>
        <Details card={card} />
        {!guest && <><TitleFriends titleId={title.id} /><ShareTitle titleId={title.id} /></>}
      </aside>
    </div>
  );
}
