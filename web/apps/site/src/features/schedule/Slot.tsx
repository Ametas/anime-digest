import { useFormat, useTranslation } from '@anime-hub/i18n';
import { SlotAction } from './SlotAction';
import { episodeLabel, type ScheduleItem } from './model';
import styles from './Slot.module.css';

interface Props {
  item: ScheduleItem;
  timeZone: string;
  out: boolean;
}

/** Строка дня: время (или «в течение дня», если известен только день), название, серия и действие. */
export function Slot({ item, timeZone, out }: Props) {
  const { t } = useTranslation('site');
  const { time } = useFormat();
  const dub = item.kind === 'dub_ru';
  return (
    <li className={out ? `${styles.slot} ${styles.out}` : styles.slot}>
      <time className={styles.time} dateTime={item.at}>{item.precision === 'exact' ? time(item.at, timeZone) : t('schedule.allDay')}</time>
      <div className={styles.main}>
        <span className={styles.name}>{item.title.name}</span>
        <span className={styles.meta}>
          {t('schedule.episode', { episode: episodeLabel(item.episode) })}
          {dub && ` · ${t('schedule.dub')}`}
          {out && ` · ${t('schedule.out')}`}
        </span>
      </div>
      <SlotAction item={item} />
    </li>
  );
}
