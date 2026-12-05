import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Cover, Highlight, OverlayButton, useRise } from '@anime-hub/ui';
import { glyphOf } from '../diary/model';
import { type Hit, seedOf } from './model';
import styles from './HitRow.module.css';

interface Props {
  hit: Hit;
  /** Строка запроса: совпадение в названии подсвечивается. */
  query: string;
  adding: boolean;
  onAdd: (hit: Hit) => void;
  /** Открыть тайтл в боковой шторке (по названию и по обложке). */
  onOpen: (hit: Hit) => void;
}

/** Строка результата: обложка и название (по ним открывается шторка тайтла), оригинал · тип · год; справа — «в дневнике: …» или «В дневник». Отказ источника объясняется строкой. */
export function HitRow({ hit, query, adding, onAdd, onOpen }: Props) {
  const { t } = useTranslation('site');
  const rise = useRise();
  const kind = hit.kind ? t(`diary.kind.${hit.kind}`, { defaultValue: hit.kind.toUpperCase() }) : null;
  const episodes = hit.episodes === null ? null : t('search.episodes', { count: hit.episodes });
  const meta = [kind, hit.year, episodes].filter(Boolean).join(' · ');
  return (
    <li {...rise} data-row className={styles.row}>
      <div className={styles.cover}>
        <Cover className={styles.thumb} src={hit.image} seed={seedOf(hit.key)} glyph={glyphOf(hit.name)} />
        {/* дубль названия для мыши: клавиатуре и скринридеру хватает кнопки-названия */}
        <OverlayButton aria-label={hit.name} aria-hidden tabIndex={-1} onClick={() => onOpen(hit)} />
      </div>
      <div className={styles.main}>
        <Button variant="link" className={styles.name} onClick={() => onOpen(hit)}><Highlight text={hit.name} query={query} /></Button>
        <span className={styles.orig}>{[hit.original && <Highlight key="o" text={hit.original} query={query} />, meta].filter(Boolean).flatMap((x, i) => (i ? [' · ', x] : [x]))}</span>
        {!hit.canAdd && !hit.inDiary && <span className={styles.orig}>{t(`search.cannotAdd.${hit.reason ?? 'other'}`, { defaultValue: t('search.cannotAdd.other') })}</span>}
      </div>
      <div className={styles.side}>
        {hit.inDiary ? (
          <Badge tone="lav">{t('search.inDiary', { status: t(`diary.status.${hit.inDiary}`).toLowerCase() })}</Badge>
        ) : (
          <Button variant="fill" size="sm" disabled={!hit.canAdd} loading={adding} aria-label={t('search.addNamed', { name: hit.name })} onClick={() => onAdd(hit)}>
            {t('search.add')}
          </Button>
        )}
      </div>
    </li>
  );
}
