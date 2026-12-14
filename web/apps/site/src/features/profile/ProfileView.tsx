import { useTranslation } from '@anime-hub/i18n';
import { Badge, Bars, Button, Panel, Stat } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { TitleCover, useOpenTitle } from '../diary';
import type { Profile, ProfileBlock } from './hooks';
import { eventLabel, initialOf } from './model';
import styles from './Profile.module.css';

/**
 * Профиль человека (свой или друга). Блоки приходят от API ровно по правам зрителя: закрытого блока в данных нет, и он не рисуется.
 * Плитки итогов, строки тайтлов, столбики жанров — общие компоненты `ui`; здесь только раскладка.
 */
export function ProfileView({ profile: p, hidden }: { profile: Profile; hidden?: ReadonlySet<ProfileBlock> }) {
  const { t, i18n } = useTranslation('site');
  const { openTitle } = useOpenTitle();
  const date = new Intl.DateTimeFormat(i18n.language, { month: 'long', year: 'numeric' });
  const number = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 });
  const when = new Intl.DateTimeFormat(i18n.language, { day: 'numeric', month: 'short' });
  const s = p.stats;
  // на своей странице блок, скрытый от друзей, помечен
  const mark = (b: ProfileBlock) => (hidden?.has(b) ? <Badge tone="off">{t('profile.hiddenFromFriends')}</Badge> : undefined);
  return (
    <div className={styles.page}>
      <header className={styles.head}>
        <span className={styles.avatar} aria-hidden="true">{initialOf(p.name)}</span>
        <div className={styles.who}>
          <h2 className={styles.name}>{p.name}</h2>
          <p className={styles.meta}>
            <span>{t('profile.since', { date: date.format(new Date(p.member_since)) })}</span>
            {p.pro && <Badge tone="lav">{t('profile.pro')}</Badge>}
            {!p.is_self && <Badge tone={p.access === 'none' ? 'off' : 'lav'}>{t('friends.row.theyShow', { level: t(`friends.level.${p.access}`).toLowerCase() })}</Badge>}
            {p.mutual_friends != null && p.mutual_friends > 0 && <span>{t('profile.mutual', { count: p.mutual_friends })}</span>}
          </p>
        </div>
      </header>
      {p.access === 'none' && <p className={styles.closed}>{t('profile.closed')}</p>}
      {s && hidden?.has('stats') && <p className={styles.note}>{t('profile.hiddenFromFriends')}: {t('profile.stats.label').toLowerCase()}</p>}
      {s && (
        <section className={styles.stats} aria-label={t('profile.stats.label')}>
          <Stat label={t('profile.stats.titles')} value={s.titles} />
          <Stat label={t('profile.stats.completed')} value={s.completed} />
          <Stat label={t('profile.stats.watching')} value={s.watching} />
          <Stat label={t('profile.stats.episodes')} value={s.episodes} />
          {s.average_rating != null && <Stat tone="fill" label={t('profile.stats.average')} value={number.format(s.average_rating)} hint={t('profile.stats.rated', { count: s.rated ?? 0 })} />}
        </section>
      )}
      <div className={styles.columns}>
        {p.watching.length > 0 && (
          <Panel title={t('profile.watching')} aside={mark('watching')} flow>
            <ul className={styles.list}>
              {p.watching.map((w) => (
                <TitleRow key={w.title.id} title={w.title} onOpen={() => openTitle(w.title.id)} aside={t('profile.episode', { count: w.progress })} />
              ))}
            </ul>
          </Panel>
        )}
        {p.favorites.length > 0 && (
          <Panel title={t('profile.favorites')} aside={mark('favorites')} flow>
            <ul className={styles.list}>
              {p.favorites.map((f) => (
                <TitleRow key={f.title.id} title={f.title} onOpen={() => openTitle(f.title.id)} aside={<b className={styles.rating} aria-label={t('friends.ofTitle.ratingLabel', { rating: f.rating })}>{f.rating}</b>} />
              ))}
            </ul>
          </Panel>
        )}
        {p.genres.length > 0 && (
          <Panel title={t('profile.genres')} aside={mark('genres')} flow>
            <Bars aria-label={t('profile.genres')} items={p.genres.map((g) => ({ key: g.name, label: g.name, value: g.percent, valueLabel: `${g.percent}%` }))} max={100} />
          </Panel>
        )}
        {p.activity.length > 0 && (
          <Panel title={t('profile.activity.title')} aside={mark('activity')} flow>
            <ul className={styles.list}>
              {p.activity.map((e) => {
                const l = eventLabel(e);
                const values = l.key === 'profile.activity.status' ? { status: t(`diary.status.${l.values.status}`, { defaultValue: String(l.values.status) }) } : l.values;
                return (
                  <TitleRow key={`${e.at}-${e.title.id}-${e.kind}`} title={e.title} onOpen={() => openTitle(e.title.id)}
                    sub={t(l.key, values)} aside={<time dateTime={e.at} className={styles.when}>{when.format(new Date(e.at))}</time>} />
                );
              })}
            </ul>
          </Panel>
        )}
      </div>
    </div>
  );
}

/** Строка тайтла: миниатюра, название (растянутая кнопка на всю строку), подпись и значение справа. */
function TitleRow({ title, onOpen, sub, aside }: { title: Profile['watching'][number]['title']; onOpen: () => void; sub?: string; aside?: ReactNode }) {
  return (
    <li className={styles.row}>
      <TitleCover title={title} className={styles.thumb} bare compact />
      <div className={styles.rowText}>
        <Button variant="row" className={styles.rowName} onClick={onOpen}>{title.name}</Button>
        {sub && <span className={styles.sub}>{sub}</span>}
      </div>
      {aside && <span className={styles.aside}>{aside}</span>}
    </li>
  );
}
