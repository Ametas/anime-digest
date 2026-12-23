import { useTranslation } from '@anime-hub/i18n';
import type { components } from '@anime-hub/api/site';
import { Button, Carousel, OverlayButton, useRise } from '@anime-hub/ui';
import { useAddToDiary } from '../search';
import { useProfile } from '../session';
import { useContinuations } from './hooks';
import { TitleCover } from './TitleCover';
import { useOpenTitle } from './useOpenTitle';
import cards from './cards.module.css';
import styles from './Continuations.module.css';

type Continuation = components['schemas']['Continuation'];

/** Строка состояния: «Выходит: 9 из 12», «Скоро», «Вышло полностью» и дата следующей серии. */
function useStateLine() {
  const { t, i18n } = useTranslation('site');
  const timeZone = useProfile().data?.timezone;
  return (c: Continuation): string => {
    const { release_status: status, episodes_aired: aired, episodes_total: total } = c.title;
    const base = status === 'anons' ? t('diary.continuations.soon')
      : status === 'ongoing' ? (total ? t('diary.continuations.airing', { aired, total }) : t('diary.continuations.airingOpen', { aired }))
        : t('diary.continuations.released');
    if (!c.next_episode_at || !timeZone) return base;
    const date = new Intl.DateTimeFormat(i18n.language, { timeZone, day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }).format(new Date(c.next_episode_at));
    return `${base} · ${t('diary.continuations.nextAt', { date })}`;
  };
}

function Slide({ item }: { item: Continuation }) {
  const { t } = useTranslation('site');
  const rise = useRise();
  const add = useAddToDiary();
  const { openTitle } = useOpenTitle();
  const stateLine = useStateLine();
  return (
    <li {...rise} className={`${cards.card} ${styles.slide}`}>
      <div data-zoom className={cards.cover}><TitleCover title={item.title} bare /></div>
      <p className={cards.name} title={item.title.name}>{item.title.name}</p>
      <OverlayButton aria-label={item.title.name} onClick={() => openTitle(item.title.id)} />
      <p className={styles.after}>{t(item.in_progress ? 'diary.continuations.afterWatching' : 'diary.continuations.after', { name: item.after.name })}</p>
      <p className={styles.state}>{stateLine(item)}</p>
      <Button size="sm" className={styles.add} loading={add.isPending} onClick={() => add.mutate({ kind: 'title', id: item.title.id })}>{t('diary.preview.add')}</Button>
    </li>
  );
}

/**
 * Блок «Продолжения»: что продолжает уже смотренное, а в дневнике ещё нет («вышел второй сезон»). Без нейросети, решает API. Нет продолжений
 * или функция выключена (`404`) — блока нет. Один компонент для экрана дневника и страницы «Рекомендации».
 */
export function ContinuationsBlock() {
  const { t } = useTranslation('site');
  const query = useContinuations();
  if (!query.data || query.data.items.length === 0) return null;
  const { items } = query.data;
  return (
    <section className={styles.block} aria-label={t('diary.continuations.label')}>
      <h2 className={styles.title}>{t('diary.continuations.title')}</h2>
      <Carousel label={t('diary.continuations.label')} prevLabel={t('diary.strip.prev')} nextLabel={t('diary.strip.next')}>
        {items.map((item) => <Slide key={item.title.id} item={item} />)}
      </Carousel>
      {items.some((i) => i.approximate) && <p className={styles.note}>{t('diary.continuations.approximate')}</p>}
    </section>
  );
}
