import { useTranslation } from '@anime-hub/i18n';
import type { components } from '@anime-hub/api/site';
import { Button, Carousel } from '@anime-hub/ui';
import { useOnHold, usePatchEntry } from './hooks';
import { TitleTile } from './TitleTile';
import styles from './Continuations.module.css';

type Item = components['schemas']['OnHoldItem'];

function Slide({ item }: { item: Item }) {
  const { t } = useTranslation('site');
  const patch = usePatchEntry(item.title.id);
  const { title, progress } = item;
  return (
    <TitleTile title={title} className={styles.slide}>
      <p className={styles.state}>{title.episodes_total ? t('diary.onHold.progress', { progress, total: title.episodes_total }) : t('diary.onHold.progressOpen', { progress })}</p>
      <Button size="sm" className={styles.add} loading={patch.isPending} onClick={() => patch.mutate({ titleId: title.id, body: { status: 'watching' } })}>{t('diary.onHold.resume')}</Button>
    </TitleTile>
  );
}

/**
 * Блок «Вернуться к отложенному»: тайтлы в статусе «отложено», сначала из франшиз, которые вам зашли. Кнопка возвращает тайтл в «Смотрю». Нет отложенного или функция
 * выключена (`404`) — блока нет.
 */
export function OnHoldBlock() {
  const { t } = useTranslation('site');
  const query = useOnHold();
  if (!query.data || query.data.items.length === 0) return null;
  return (
    <section className={styles.block} aria-label={t('diary.onHold.label')}>
      <h2 className={styles.title}>{t('diary.onHold.title')}</h2>
      <Carousel label={t('diary.onHold.label')} prevLabel={t('diary.strip.prev')} nextLabel={t('diary.strip.next')}>
        {query.data.items.map((item) => <Slide key={item.title.id} item={item} />)}
      </Carousel>
    </section>
  );
}
