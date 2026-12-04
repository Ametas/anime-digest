import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Cover } from '@anime-hub/ui';
import { glyphOf } from '../diary/model';
import { type Hit, seedOf } from './model';
import styles from './HitRow.module.css';

interface Props {
  hit: Hit;
  adding: boolean;
  onAdd: (hit: Hit) => void;
}

/** Строка результата: обложка, название, тип и год; справа — статус в дневнике или «Добавить». Отказ источника объясняется текстом, а не молчанием. */
export function HitRow({ hit, adding, onAdd }: Props) {
  const { t } = useTranslation('site');
  const kind = hit.kind ? t(`diary.kind.${hit.kind}`, { defaultValue: hit.kind.toUpperCase() }) : null;
  const episodes = hit.episodes === null ? null : t('search.episodes', { count: hit.episodes });
  const meta = [kind, hit.year, episodes].filter(Boolean).join(' · ');
  return (
    <li className={styles.row}>
      <Cover className={styles.thumb} src={hit.image} seed={seedOf(hit.key)} glyph={glyphOf(hit.name)} />
      <div className={styles.main}>
        <span className={styles.name}>{hit.name}</span>
        {hit.original && <span className={styles.orig}>{hit.original}</span>}
        {meta && <span className={styles.meta}>{meta}</span>}
        {!hit.canAdd && !hit.inDiary && <span className={styles.meta}>{t(`search.cannotAdd.${hit.reason ?? 'other'}`, { defaultValue: t('search.cannotAdd.other') })}</span>}
      </div>
      <div className={styles.side}>
        {hit.inDiary ? (
          <Badge tone="ok">{t('search.inDiary', { status: t(`diary.status.${hit.inDiary}`) })}</Badge>
        ) : (
          <Button variant="fill" size="sm" disabled={!hit.canAdd} loading={adding} aria-label={t('search.addNamed', { name: hit.name })} onClick={() => onAdd(hit)}>
            {t('search.add')}
          </Button>
        )}
      </div>
    </li>
  );
}
