import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, OverlayButton, useRise } from '@anime-hub/ui';
import { TitleCover, useOpenTitle } from '../diary';
import { SlotAction } from './SlotAction';
import { episodeLabel, type ScheduleItem } from './model';
import styles from './Slot.module.css';

interface Props {
  item: ScheduleItem;
  timeZone: string;
  /** Серия уже вышла: карточка приглушена и подписана. */
  out: boolean;
}

/** Карточка серии в ленте дня: обложка слева; справа время, номер серии, название (по нему и по обложке открывается тайтл), тип и действие. */
export function Slot({ item, timeZone, out }: Props) {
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
          {/* дубль названия для мыши: скринридеру и клавиатуре хватает кнопки-названия */}
          <OverlayButton aria-label={title.name} aria-hidden tabIndex={-1} onClick={() => openTitle(title.id)} />
        </div>
        <div className={styles.body}>
          <div className={styles.head}>
            <time dateTime={item.at}>{item.precision === 'exact' ? time(item.at, timeZone) : t('schedule.allDay')}</time>
            <Badge tone="lav">{t('schedule.episode', { episode: episodeLabel(item.episode) })}</Badge>
            {item.kind === 'dub_ru' && <Badge>{t('schedule.dub')}</Badge>}
            {out && <Badge tone="off">{t('schedule.out')}</Badge>}
          </div>
          <Button variant="link" className={styles.name} title={title.name} onClick={() => openTitle(title.id)}>
            <span className={styles.clamp}>{title.name}</span>
          </Button>
          {meta && <div className={styles.meta}>{meta}</div>}
          <div className={styles.action}><SlotAction item={item} /></div>
        </div>
      </div>
    </li>
  );
}
