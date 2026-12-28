import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, useRise } from '@anime-hub/ui';
import { Link } from 'react-router';
import { TitleCover, titlePath, useOpenTitle } from '../diary';
import { SlotAction } from './SlotAction';
import { episodeLabel, type ScheduleItem } from './model';
import styles from './Slot.module.css';

interface Props {
  item: ScheduleItem;
  timeZone: string;
  /** Серия уже вышла: карточка приглушена и подписана. */
  out: boolean;
  /** Открытая страница: тайтл — ссылкой на его страницу, без действий дневника. */
  open?: boolean;
}

/** Карточка серии в ленте дня: обложка слева; справа время, номер серии, название, тип и действие. Тайтл открывается по любому месту карточки. */
export function Slot({ item, timeZone, out, open }: Props) {
  const { t } = useTranslation('site');
  const { time } = useFormat();
  const { openTitle } = useOpenTitle();
  const rise = useRise();
  const { title } = item;
  const meta = [title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null, title.year].filter(Boolean).join(' · ');
  return (
    <li {...rise} className={out ? `${styles.slot} ${styles.past}` : styles.slot}>
      <div className={styles.card}>
        <div className={styles.cover}>
          <TitleCover title={title} bare />
        </div>
        <div className={styles.body}>
          <div className={styles.head}>
            <time dateTime={item.at}>{item.precision === 'exact' ? time(item.at, timeZone) : t('schedule.allDay')}</time>
            <Badge tone="lav">{t('schedule.episode', { episode: episodeLabel(item.episode) })}</Badge>
            {item.kind === 'dub_ru' && <Badge>{t('schedule.dub')}</Badge>}
            {out && <Badge tone="off">{t('schedule.out')}</Badge>}
          </div>
          {open ? (
            <Button asChild variant="row" className={styles.name} title={title.name}>
              <Link to={titlePath(title.id, title.slug, 'anime')}><span className={styles.clamp}>{title.name}</span></Link>
            </Button>
          ) : (
            <Button variant="row" className={styles.name} title={title.name} onClick={() => openTitle(title.id)}>
              <span className={styles.clamp}>{title.name}</span>
            </Button>
          )}
          {meta && <div className={styles.meta}>{meta}</div>}
          {!open && <div className={styles.action}><SlotAction item={item} /></div>}
        </div>
      </div>
    </li>
  );
}
