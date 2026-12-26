import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button } from '@anime-hub/ui';
import { Link } from 'react-router';
import { TitlePreview } from '../diary/TitlePreview';
import { FranchiseSheetSkeleton, TitleSheetSkeleton } from '../diary/SheetSkeleton';
import { TitleSheetContent } from '../diary/TitleSheet';
import { useOpenTitle } from '../diary/useOpenTitle';
import { type Media, mediaQuery, wordsFor } from '../media/model';
import { HitRow } from './HitRow';
import { RateLimitNote } from './RateLimitNote';
import { useAddSourceFranchise, useAddToDiary, useSourceCard, useSourceFranchise, useSources } from './hooks';
import { fromSourceHit, type Hit } from './model';
import { seedOf } from './model';
import styles from './SourceSheets.module.css';

/** Текст ошибки загрузки: «слишком много запросов» отличаем от остальных, чтобы человек знал, что подождать достаточно. */
function useErrorText() {
  const { t } = useTranslation('site');
  return (error: unknown) => (error instanceof ApiError && error.status === 429 ? t('search.rateLimited') : t('search.sheet.error'));
}

/**
 * Шторка тайтла из результатов поиска. Если тайтл уже есть в каталоге, открывается обычная шторка записи (или карточка каталога);
 * если нет — карточка источника: описание, жанры, «В дневник» и «Состав франшизы».
 */
export function SourceCardContent({ source, externalId, media = 'anime' }: { source: string; externalId: string; media?: Media }) {
  const { t } = useTranslation('site');
  const card = useSourceCard(source, externalId, media);
  const add = useAddToDiary();
  const sources = useSources();
  const { openSourceFranchise } = useOpenTitle();
  const errorText = useErrorText();
  if (card.isPending) return <TitleSheetSkeleton />;
  if (card.isError) return <p role="alert">{errorText(card.error)}</p>;
  const data = card.data;
  if (data.title_id != null) return <TitleSheetContent id={data.title_id} />;
  const total = data.manga ? data.manga.chapters_total : data.episodes_total;
  const kind = data.kind ? t(`diary.kind.${data.kind}`, { defaultValue: data.kind.toUpperCase() }) : null;
  const meta = [kind, data.year, total != null ? t('search.episodes', { count: total, context: wordsFor(media) }) : null].filter(Boolean).join(' · ');
  const original = data.names.find((n) => n.kind === 'orig')?.name;
  // состав есть, если источник знает франшизы или тайтл уже назвал свою (`group_key`)
  const hasFranchises = media === 'anime' && (Boolean(data.group_key) || (sources.data?.sources.find((s) => s.code === source)?.capabilities?.franchises ?? false));
  return (
    <TitlePreview seed={seedOf(`${source}:${externalId}`)} name={data.display_name} original={original} poster={data.image_url} meta={meta} genres={data.genres} description={data.description}>
      <p className={styles.source}>{t('search.sheet.source', { name: data.source_name })}</p>
      <div className={styles.actions}>
        <Button variant="fill" disabled={!data.can_add} loading={add.isPending} onClick={() => add.mutate({ kind: 'source', source, externalId, media: mediaQuery(media) })}>{t('search.add')}</Button>
        {hasFranchises && <Button onClick={() => openSourceFranchise(source, externalId)}>{t('search.sheet.franchise')}</Button>}
      </div>
      {!data.can_add && <p className={styles.source}>{t(`search.cannotAdd.${data.can_add_reason ?? 'other'}`, { defaultValue: t('search.cannotAdd.other') })}</p>}
      {add.isError && <p role="alert">{t('search.addError')}</p>}
    </TitlePreview>
  );
}

/** Шторка состава франшизы у источника: сезоны, фильмы и спешлы по порядку; у каждого «В дневник», по названию открывается карточка; сверху — «Добавить всю франшизу». */
export function SourceFranchiseContent({ source, externalId }: { source: string; externalId: string }) {
  const { t } = useTranslation('site');
  const franchise = useSourceFranchise(source, externalId);
  const add = useAddSourceFranchise();
  const addTitle = useAddToDiary();
  const { openSource } = useOpenTitle();
  const errorText = useErrorText();
  if (franchise.isPending) return <FranchiseSheetSkeleton />;
  if (franchise.isError) return <p role="alert">{errorText(franchise.error)}</p>;
  const first = franchise.data.pages[0]!;
  // источник не ответил или не знает франшизу: говорим причину, а не рисуем пустую франшизу
  if (first.status === 'rate_limited') return <RateLimitNote seconds={first.retry_after_secs ?? null} onRetry={() => void franchise.refetch()} />;
  if (first.status === 'unavailable') return <p role="alert">{t('search.unavailable')} {first.retryable && <Button size="sm" onClick={() => void franchise.refetch()}>{t('search.retry')}</Button>}</p>;
  if (first.status === 'empty' || first.items.length === 0) return <p role="status" className={styles.source}>{t('search.sheet.noFranchise')}</p>;
  const hits = franchise.data.pages.flatMap((p) => p.items.map(fromSourceHit));
  const open = (hit: Hit) => { if (hit.source) openSource(hit.source.code, hit.source.externalId); };
  const result = add.data;
  return (
    <div className={styles.members}>
      {first.name && <h3 className={styles.title}>{first.name}</h3>}
      <p className={styles.source}>{t('search.sheet.inDiary', { total: first.total, count: first.in_diary })}</p>
      <div className={styles.actions}>
        <Button variant="fill" loading={add.isPending} onClick={() => add.mutate({ source, externalId })}>{t('search.group.addAll')}</Button>
        {result && !result.limit_reached && <Link to="/diary" className={styles.go}>{t('search.goDiary')}</Link>}
      </div>
      {result && <p role="status" className={styles.source}>{result.limit_reached ? t('diary.sheet.limit') : t('search.sheet.added', { added: result.added, existing: result.existing })}</p>}
      {add.isError && <p role="alert">{t('search.addError')}</p>}
      <ul className={styles.list}>
        {hits.map((h) => <HitRow key={h.key} hit={h} query="" adding={addTitle.isPending && addTitle.variables?.kind === 'source' && h.source?.externalId === addTitle.variables.externalId} onAdd={(x) => addTitle.mutate(x.target)} onOpen={open} />)}
      </ul>
      {franchise.hasNextPage && <Button loading={franchise.isFetchingNextPage} onClick={() => void franchise.fetchNextPage()}>{t('search.more')}</Button>}
      {first.side_total > 0 && <Badge>{t('search.sheet.side', { count: first.side_total })}</Badge>}
    </div>
  );
}
