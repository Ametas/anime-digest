import { useTranslation } from '@anime-hub/i18n';
import { Button, Cover } from '@anime-hub/ui';
import { useAddToDiary } from '../search';
import { useTitleCard } from './hooks';
import { glyphOf } from './model';
import styles from './TitleSheet.module.css';

/** Шторка тайтла, которого нет в дневнике (например, открыт из расписания): карточка каталога и «В дневник». После добавления шторка сама переходит к записи. */
export function CatalogPreview({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const card = useTitleCard(id);
  const add = useAddToDiary();
  if (card.isPending) return <p role="status">{t('diary.loading')}</p>;
  if (card.isError) return <p role="alert">{t('diary.error')}</p>;
  const title = card.data.title;
  const kind = title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null;
  const meta = [kind, title.year, title.episodes_total != null ? t('diary.preview.episodes', { count: title.episodes_total }) : null].filter(Boolean).join(' · ');
  const orig = title.name_orig && title.name_orig !== title.name ? title.name_orig : null;
  return (
    <div className={styles.sheet}>
      <div className={styles.hero}>
        <Cover fill className={styles.heroCover} src={title.poster_url} seed={title.id} glyph={glyphOf(title.name)} meta={meta} />
        <div className={styles.heroBot} aria-hidden="true">
          <span className={styles.heroTitle}>{title.name}</span>
          {orig && <span className={styles.heroOrig}>{orig}</span>}
        </div>
      </div>
      <p className={styles.pc}>{meta}</p>
      {title.genres.length > 0 && <p className={styles.src}>{title.genres.join(' · ')}</p>}
      {title.description && <p className={styles.desc}>{title.description}</p>}
      <Button variant="fill" loading={add.isPending} onClick={() => add.mutate({ kind: 'title', id })}>{t('diary.preview.add')}</Button>
      {add.isError && <p role="alert">{t('diary.error')}</p>}
    </div>
  );
}
