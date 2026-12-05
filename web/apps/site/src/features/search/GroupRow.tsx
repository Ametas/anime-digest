import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Cover, OverlayButton, useRise } from '@anime-hub/ui';
import { glyphOf } from '../diary/model';
import { type Group, seedOf } from './model';
import styles from './HitRow.module.css';

interface Props {
  group: Group;
  adding: boolean;
  /** Открыть состав франшизы в боковой шторке. */
  onOpen: (group: Group) => void;
  /** Добавить в дневник всю франшизу сразу. */
  onAddAll: (group: Group) => void;
}

/** Строка франшизы в режиме «по франшизам»: обложка лучшего тайтла, название, сколько тайтлов найдено и сколько уже в дневнике; «Состав» открывает шторку, «Добавить всю» кладёт в дневник всё сразу. */
export function GroupRow({ group, adding, onOpen, onAddAll }: Props) {
  const { t } = useTranslation('site');
  const rise = useRise();
  const lead = group.lead;
  const info = group.lookup ? t('search.group.lookup') : t('search.group.titles', { count: group.titles });
  return (
    <li {...rise} data-row className={styles.row}>
      <div className={styles.cover}>
        <Cover className={styles.thumb} src={lead?.image} seed={seedOf(group.key)} glyph={glyphOf(group.name)} meta={t('diary.franchise.label')} />
        <OverlayButton aria-label={group.name} aria-hidden tabIndex={-1} onClick={() => onOpen(group)} />
      </div>
      <div className={styles.main}>
        <Button variant="link" className={styles.name} onClick={() => onOpen(group)}>{group.name}</Button>
        <span className={styles.orig}>{[t('diary.franchise.label'), info, group.inDiary > 0 && t('search.group.inDiary', { count: group.inDiary })].filter(Boolean).join(' · ')}</span>
      </div>
      <div className={styles.sub}>
        {group.inDiary > 0 && group.inDiary >= group.titles && !group.lookup && <Badge tone="lav">{t('search.group.allIn')}</Badge>}
        <Button size="sm" aria-label={t('search.group.openNamed', { name: group.name })} onClick={() => onOpen(group)}>{t('search.group.open')}</Button>
        <Button variant="fill" size="sm" loading={adding} aria-label={t('search.group.addAllNamed', { name: group.name })} onClick={() => onAddAll(group)}>{t('search.group.addAll')}</Button>
      </div>
    </li>
  );
}
