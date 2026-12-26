import { useTranslation } from '@anime-hub/i18n';
import type { components } from '@anime-hub/api/site';
import { ExternalLink, OverlayButton, Progress } from '@anime-hub/ui';
import { type CSSProperties, useId } from 'react';
import { Link } from 'react-router';
import { mediaOf } from '../media';
import styles from './ReadOn.module.css';
import { seasonPlace } from './seasonPlace';
import { TitleCover } from './TitleCover';
import { titlePath } from './titlePath';

type Source = components['schemas']['AnimeSource'];
type Coverage = components['schemas']['AnimeCoverage'];

/** Какие главы рассказало это аниме: словами и полосой, где главы прошлых сезонов бледнее. */
function Covered({ coverage: c, name }: { coverage: Coverage; name: string }) {
  const { t } = useTranslation('site');
  const share = (chapter: number) => (c.total ? (chapter / c.total) * 100 : 0);
  const own = c.in_season;
  const whole = c.to != null && c.total != null;
  const range = own ? t(own.from && own.from.season === own.to.season ? 'diary.readOn.seasonRange' : 'diary.readOn.seasonUpTo', { season: own.to.season, from: own.from?.chapter, to: own.to.chapter }) : c.to == null
    ? t('diary.readOn.volume', { volume: c.volume })
    : t(c.from == null ? 'diary.readOn.upTo' : 'diary.readOn.range', { from: c.from, to: c.to });
  return (
    <>
      {whole && <Progress value={share(c.to!)} from={share((c.from ?? 1) - 1)} aria-label={t('diary.readOn.bar', { name })} />}
      <p className={styles.range}>{whole ? t(own ? 'diary.readOn.seasonTotal' : 'diary.readOn.ofTotal', { range, total: c.total }) : range}</p>
      {c.next != null && <p className={styles.next}>{own?.next ? t('diary.readOn.nextPlace', { place: seasonPlace(t, own.next) }) : t('diary.readOn.next', { chapter: c.next })}</p>}
      {c.to != null && c.next == null && <p className={styles.next}>{t('diary.readOn.whole')}</p>}
      {c.differs && <p className={styles.note}>{t('diary.readOn.differs')}</p>}
    </>
  );
}

interface Props {
  sources?: Source[];
  /** Открыть мангу на месте (в шторке); без него карточка — ссылка на страницу. */
  onOpen?: (id: number) => void;
  /** Уровень заголовка: на странице тайтла это раздел, в шторке — подраздел. */
  heading?: 'h2' | 'h4';
  className?: string;
  style?: CSSProperties;
}

/** Манга, по которой снято аниме: до какой главы оно дошло и с какой читать дальше. Не знаем первоисточника — блока нет. */
export function ReadOn({ sources = [], onOpen, heading: Heading = 'h4', className, style }: Props) {
  const { t } = useTranslation('site');
  const head = useId();
  if (sources.length === 0) return null;
  const credit = sources.find((s) => s.coverage?.url)?.coverage?.url;
  return (
    <section className={className ?? styles.block} aria-labelledby={head} style={style}>
      <Heading id={head}>{t('diary.readOn.title')}</Heading>
      <ul className={styles.list}>
        {sources.map(({ title, coverage, in_diary }) => (
          <li key={title.id} className={styles.item}>
            <div data-zoom className={styles.cover}><TitleCover title={title} bare compact /></div>
            <div className={styles.text}>
              <p className={styles.name}>{title.name}</p>
              <p className={styles.meta}>{[title.kind && t(`diary.kind.${title.kind}`, { defaultValue: title.kind }), title.year, in_diary && t('diary.readOn.inDiary')].filter(Boolean).join(' · ')}</p>
              {coverage && <Covered coverage={coverage} name={title.name} />}
            </div>
            {onOpen
              ? <OverlayButton aria-label={title.name} onClick={() => onOpen(title.id)} />
              : <OverlayButton asChild aria-label={title.name}><Link to={titlePath(title.id, title.slug, mediaOf(title))} /></OverlayButton>}
          </li>
        ))}
      </ul>
      {credit && <p className={styles.note}>{t('diary.readOn.credit')} <ExternalLink href={credit}>{t('titlePage.provider.mangaupdates')}</ExternalLink></p>}
    </section>
  );
}
