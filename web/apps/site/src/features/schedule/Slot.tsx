import { useFormat, useTranslation } from '@anime-hub/i18n';
import { useRise } from '@anime-hub/ui';
import { SlotAction } from './SlotAction';
import { episodeLabel, type ScheduleItem } from './model';
import styles from './Slot.module.css';

interface Props {
  item: ScheduleItem;
  timeZone: string;
  /** Серия уже вышла: строка приглушена и подписана. */
  out: boolean;
}

/** Строка дня: время (или «в течение дня», если известен только день), название, серия и действие. */
export function Slot({ item, timeZone, out }: Props) {
  const { t } = useTranslation('site');
  const { time } = useFormat();
  const rise = useRise();
  return (
    <li {...rise} className={out ? `${styles.slot} ${styles.past}` : styles.slot}>
      <time dateTime={item.at}>{item.precision === 'exact' ? time(item.at, timeZone) : t('schedule.allDay')}</time>
      <div className={styles.box}>
        <div className={styles.text}>
          <div className={styles.name}>{item.title.name}</div>
          <div className={styles.meta}>
            {t('schedule.episode', { episode: episodeLabel(item.episode) })}
            {item.kind === 'dub_ru' && ` · ${t('schedule.dub')}`}
            {out && ` · ${t('schedule.out')}`}
          </div>
        </div>
        <SlotAction item={item} />
      </div>
    </li>
  );
}
