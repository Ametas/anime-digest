import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, Skeleton, SkeletonGroup, SkeletonList } from '@anime-hub/ui';
import { useState } from 'react';
import { type Media, MediaSwitch, useMedia, wordsFor } from '../media';
import { ContinuationsBlock, OnHoldBlock, useDiarySettings } from '../diary';
import { useRecFacets, useRecommendations } from './hooks';
import { EMPTY, type Filters, narrowed, NO_LIMITS } from './model';
import { HiddenBlock } from './HiddenBlock';
import { RecommendationCard } from './RecommendationCard';
import { Toolbar } from './Toolbar';
import styles from './Recommendations.module.css';

/** Подбор без нейросети: настроение и фильтры одной строкой, ниже карточки с «почему подходит». Работает на оценках и жанрах пользователя; выключенная функция показывает пояснение. */
export function AlgoView() {
  const { media } = useMedia();
  // у разделов разные жанры и виды, поэтому фильтры одного к другому не относятся
  return <><MediaSwitch /><Picks key={media} media={media} /></>;
}

/** Подбор раздела. У манги нет разметки тегами и порядка частей, поэтому настроения, «Мой вкус», продолжения и отложенное — только у аниме. */
function Picks({ media }: { media: Media }) {
  const { t } = useTranslation('site');
  const { number } = useFormat();
  const facets = useRecFacets(media);
  const settings = useDiarySettings();
  const [filters, setFilters] = useState<Filters>(EMPTY);
  const set = (patch: Partial<Filters>) => setFilters((f) => ({ ...f, ...patch }));
  // побочные истории по умолчанию — как «только основная история» в настройках дневника; пока настройка не загрузилась, список не запрашиваем
  const side = filters.side ?? (settings.data ? !settings.data.main_story_only : null);
  const list = useRecommendations(media, filters, side ?? false, facets.isSuccess && side !== null);

  if (facets.isError) return <EmptyState title={t('recommendations.off.title')}>{t('recommendations.off.hint')}</EmptyState>;
  if (!facets.data) {
    // строка управления и список на своих местах
    return (
      <SkeletonGroup className={styles.screen} aria-label={t('recommendations.loading')}>
        <Skeleton width="100%" height="60px" />
        <SkeletonList rows={5} thumb="cover" trailing />
      </SkeletonGroup>
    );
  }

  const pages = list.data?.pages ?? [];
  const items = pages.flatMap((p) => p.items);
  const head = pages[0];

  return (
    <div className={styles.screen}>
      {media === 'anime' && <><ContinuationsBlock /><OnHoldBlock /></>}
      <Toolbar media={media} facets={facets.data} filters={filters} set={set} side={side ?? false} pool={head?.pool} />

      {list.isError ? (
        <EmptyState title={t('recommendations.error')} action={<Button onClick={() => list.refetch()}>{t('recommendations.retry')}</Button>} />
      ) : !head ? (
        <SkeletonList rows={5} thumb="cover" trailing aria-label={t('recommendations.loading')} />
      ) : (
        <>
          {!head.profile_ready && <p className={styles.pool}>{t('recommendations.noProfile', { context: wordsFor(media) })}</p>}
          {head.truncated && <p className={styles.pool}>{t('recommendations.truncated', { context: wordsFor(media) })}</p>}
          {head.untagged_hidden != null && head.untagged_hidden > 0 && <p className={styles.pool}>{t('recommendations.tags.untaggedHidden', { formatted: number(head.untagged_hidden) })}</p>}
          {items.length === 0 ? (
            <EmptyState
              title={t('recommendations.empty.title')}
              action={narrowed(filters) ? <Button onClick={() => set(NO_LIMITS)}>{t('recommendations.empty.reset')}</Button> : undefined}
            >
              {t('recommendations.empty.hint', { context: wordsFor(media) })}
            </EmptyState>
          ) : (
            <ol className={styles.list} aria-label={t('recommendations.title')}>
              {items.map((rec, i) => <RecommendationCard key={rec.title.id} rec={rec} best={i === 0 && (media === 'anime' || head.profile_ready)} />)}
            </ol>
          )}
          {list.hasNextPage && <Button className={styles.more} loading={list.isFetchingNextPage} onClick={() => list.fetchNextPage()}>{t('recommendations.more')}</Button>}
        </>
      )}
      <HiddenBlock media={media} />
    </div>
  );
}
