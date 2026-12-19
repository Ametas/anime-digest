import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, Chip, EmptyState, Segmented, Select, Skeleton, SkeletonGroup, SkeletonList } from '@anime-hub/ui';
import { useState } from 'react';
import { ContinuationsBlock, OnHoldBlock, useDiarySettings } from '../diary';
import { useRecFacets, useRecommendations } from './hooks';
import { EMPTY, type Filters, type Mood, narrowed, NEUTRAL, years } from './model';
import { HiddenBlock } from './HiddenBlock';
import { TagFilters } from './TagFilters';
import { TasteBlock } from './TasteBlock';
import { RecommendationCard } from './RecommendationCard';
import styles from './Recommendations.module.css';

const ANY = '';
/** Сколько жанров видно сразу; остальные — по кнопке. */
const GENRES_SHOWN = 12;

/** Подбор без нейросети: фильтры по году, виду и жанрам, переключатели правил дневника, список с «почему подходит». Работает на оценках и жанрах пользователя; выключенная функция показывает пояснение. */
export function AlgoView() {
  const { t } = useTranslation('site');
  const { number } = useFormat();
  const facets = useRecFacets();
  const settings = useDiarySettings();
  const [filters, setFilters] = useState<Filters>(EMPTY);
  const [allGenres, setAllGenres] = useState(false);
  const set = (patch: Partial<Filters>) => setFilters((f) => ({ ...f, ...patch }));
  // побочные истории по умолчанию — как «только основная история» в настройках дневника; пока настройка не загрузилась, список не запрашиваем
  const side = filters.side ?? (settings.data ? !settings.data.main_story_only : null);
  const list = useRecommendations(filters, side ?? false, facets.isSuccess && side !== null);

  if (facets.isError) return <EmptyState title={t('recommendations.off.title')}>{t('recommendations.off.hint')}</EmptyState>;
  if (!facets.data) {
    // фильтры и список на своих местах: два поля, ряд фишек, строки рекомендаций
    return (
      <SkeletonGroup className={styles.screen} aria-label={t('recommendations.loading')}>
        <div className={styles.panel}>
          <div className={styles.filters}><Skeleton width="11rem" height="40px" /><Skeleton width="11rem" height="40px" /></div>
          <Skeleton width="min(36rem, 100%)" height="34px" />
        </div>
        <SkeletonList rows={5} thumb="cover" trailing />
      </SkeletonGroup>
    );
  }

  const pages = list.data?.pages ?? [];
  const items = pages.flatMap((p) => p.items);
  const head = pages[0];
  const yearOptions = [{ value: ANY, label: t('recommendations.year.any') }, ...years(facets.data).map((y) => ({ value: String(y), label: String(y) }))];
  const genres = allGenres ? facets.data.genres : facets.data.genres.slice(0, GENRES_SHOWN);
  // шкала тона: «полегче» — «как обычно» — «помрачнее» (взаимоисключение видно из самой шкалы)
  const [first, ...rest] = facets.data.tones;
  const tones: (Mood | typeof NEUTRAL)[] = first ? [first, NEUTRAL, ...rest] : [];
  const toggle = <T,>(arr: T[], v: T) => (arr.includes(v) ? arr.filter((x) => x !== v) : [...arr, v]);

  return (
    <div className={styles.screen}>
      <ContinuationsBlock />
      <OnHoldBlock />
      <TasteBlock />
      <section className={styles.panel} aria-label={t('recommendations.filters.label')}>
        <div className={styles.filters}>
          <Select label={t('recommendations.year.from')} options={yearOptions} value={filters.yearFrom} onValueChange={(yearFrom) => set({ yearFrom })} />
          <Select label={t('recommendations.year.to')} options={yearOptions} value={filters.yearTo} onValueChange={(yearTo) => set({ yearTo })} />
        </div>
        <div className={styles.group}>
          <p className={styles.label}>{t('recommendations.mood.label')}</p>
          <div className={styles.chips}>
            {tones.length > 0 && <Segmented aria-label={t('recommendations.mood.tone')} value={filters.tone} onValueChange={(tone) => set({ tone })} options={tones.map((m) => ({ value: m, label: t(`recommendations.mood.${m}`) }))} />}
            {facets.data.moods.map((m) => (
              <Chip key={m} pressed={filters.moods.includes(m)} onPressedChange={() => set({ moods: toggle(filters.moods, m) })}>{t(`recommendations.mood.${m}`)}</Chip>
            ))}
          </div>
          <p className={styles.pool}>{t('recommendations.mood.hint')}</p>
        </div>
        <div className={styles.group}>
          <p className={styles.label}>{t('recommendations.kind')}</p>
          <div className={styles.chips}>
            {facets.data.kinds.map((k) => (
              <Chip key={k} pressed={filters.kinds.includes(k)} onPressedChange={() => set({ kinds: toggle(filters.kinds, k) })}>{t(`diary.kind.${k}`, { defaultValue: k.toUpperCase() })}</Chip>
            ))}
          </div>
        </div>
        <div className={styles.group}>
          <p className={styles.label}>{t('recommendations.genres')}</p>
          <div className={styles.chips}>
            {genres.map((g) => (
              <Chip key={g.id} pressed={filters.genres.includes(g.id)} onPressedChange={() => set({ genres: toggle(filters.genres, g.id) })}>{g.name}</Chip>
            ))}
            {facets.data.genres.length > GENRES_SHOWN && (
              <Button variant="link" size="sm" onClick={() => setAllGenres((v) => !v)}>{allGenres ? t('recommendations.genresLess') : t('recommendations.genresMore')}</Button>
            )}
          </div>
        </div>
        <TagFilters facets={facets.data} filters={filters} set={set} />
        <div className={styles.group}>
          <p className={styles.label}>{t('recommendations.rules.label')}</p>
          <div className={styles.chips}>
            <Chip pressed={side ?? false} onPressedChange={(v) => set({ side: v })}>{t('recommendations.rules.side')}</Chip>
            <Chip pressed={filters.prequels} onPressedChange={(prequels) => set({ prequels })}>{t('recommendations.rules.prequels')}</Chip>
            <Chip pressed={filters.planned} onPressedChange={(planned) => set({ planned })}>{t('recommendations.rules.planned')}</Chip>
          </div>
        </div>
      </section>

      {list.isError ? (
        <EmptyState title={t('recommendations.error')} action={<Button onClick={() => list.refetch()}>{t('recommendations.retry')}</Button>} />
      ) : !head ? (
        <SkeletonList rows={5} thumb="cover" trailing aria-label={t('recommendations.loading')} />
      ) : (
        <>
          <p className={styles.pool} aria-live="polite">{t('recommendations.pool', { formatted: number(head.pool) })}</p>
          {!head.profile_ready && <p className={styles.pool}>{t('recommendations.noProfile')}</p>}
          {head.truncated && <p className={styles.pool}>{t('recommendations.truncated')}</p>}
          {head.untagged_hidden != null && head.untagged_hidden > 0 && <p className={styles.pool}>{t('recommendations.tags.untaggedHidden', { formatted: number(head.untagged_hidden) })}</p>}
          {items.length === 0 ? (
            <EmptyState
              title={t('recommendations.empty.title')}
              action={narrowed(filters) ? <Button onClick={() => set({ yearFrom: '', yearTo: '', kinds: [], genres: [], tags: [], tagsNot: [], levels: {} })}>{t('recommendations.empty.reset')}</Button> : undefined}
            >
              {t('recommendations.empty.hint')}
            </EmptyState>
          ) : (
            <ol className={styles.list} aria-label={t('recommendations.title')}>
              {items.map((rec, i) => <RecommendationCard key={rec.title.id} rec={rec} index={i} best={i === 0} />)}
            </ol>
          )}
          {list.hasNextPage && <Button className={styles.more} loading={list.isFetchingNextPage} onClick={() => list.fetchNextPage()}>{t('recommendations.more')}</Button>}
        </>
      )}
      <HiddenBlock />
    </div>
  );
}
