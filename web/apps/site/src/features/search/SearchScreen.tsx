import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, Chip, SearchField, toast, useDebounce } from '@anime-hub/ui';
import { type ReactNode, useEffect, useState } from 'react';
import { useNavigate } from 'react-router';
import { useAddFranchise } from '../diary/hooks';
import { useOpenTitle } from '../diary/useOpenTitle';
import { hasTouch } from '../gestures';
import { MediaSwitch, useMedia, withMedia, wordsFor } from '../media';
import { VoiceInput } from '../speech';
import { ANYWHERE, useAddSourceFranchise, useAddToDiary, useSearch, useSources } from './hooks';
import { CATALOG, type Group, type Hit, MAX_QUERY, MIN_QUERY } from './model';
import { Results } from './Results';
import { SearchSkeleton } from './SearchSkeleton';
import { Recent } from './Recent';
import { useRecent } from './useRecent';
import styles from './SearchScreen.module.css';

/** Пауза после последней нажатой клавиши до запроса к источнику: короче нельзя, каждая буква тратила бы лимит чужого API. */
const SOURCE_PAUSE_MS = 700;
/** Свой каталог ничего не стоит и лимитов не имеет, поэтому ищем почти сразу. */
const CATALOG_PAUSE_MS = 180;

/** Тексты ошибок добавления: лимит тарифа и «слишком много запросов» отличаем от остальных. */
function addErrorText(t: (key: string) => string, e: unknown) {
  if (e instanceof ApiError && e.code === 'limit_exceeded') return t('search.limit');
  if (e instanceof ApiError && (e.code === 'rate_limited' || e.status === 429)) return t('search.rateLimited');
  return t('search.addError');
}

/**
 * Поиск каталога: строка (запрос уходит после паузы в наборе или по Enter), чипы источников и режим «по франшизам», результаты, добавление в дневник и открытие тайтла или франшизы в боковой шторке. Лимиты и допуск источников решает API.
 */
export function SearchScreen({ children }: { /** Каталог: виден, пока строка пуста. */ children?: ReactNode }) {
  const { t } = useTranslation('site');
  const navigate = useNavigate();
  const { openTitle, openFranchise, openSource, openSourceFranchise } = useOpenTitle();
  const sources = useSources();
  const { media } = useMedia();
  const manga = media === 'manga';
  const [text, setText] = useState('');
  const [forced, setForced] = useState<string | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const [grouped, setGrouped] = useState(false);
  const trimmed = text.trim();
  // у манги спрашиваем только источники, у которых она есть
  const list = (sources.data?.sources ?? []).filter((s) => !manga || s.manga);
  // сначала свой каталог: он мгновенный и без лимитов; источник — отдельным чипом, по кнопке «Не нашли?» или сам, если в каталоге пусто
  const source = list.some((s) => s.code === chosen) ? chosen! : CATALOG;
  const paused = useDebounce(trimmed, source === CATALOG ? CATALOG_PAUSE_MS : SOURCE_PAUSE_MS);
  const settled = useDebounce(trimmed, SOURCE_PAUSE_MS);
  // Enter отправляет запрос сразу; пока текст тот же, пауза не нужна
  const q = trimmed.length < MIN_QUERY || forced === trimmed ? trimmed : paused;
  const typing = trimmed !== q && trimmed.length >= MIN_QUERY;
  const [recent, remember] = useRecent();
  const fallbackCode = list.find((s) => s.code === sources.data?.default_source)?.code ?? list[0]?.code ?? null;
  const fallbackName = list.find((s) => s.code === fallbackCode)?.name ?? '';
  // «По франшизам» есть у каталога всегда, у источника — если он знает франшизы
  const canGroup = !manga && (source === CATALOG || (list.find((s) => s.code === source)?.capabilities?.franchises ?? false));
  const search = useSearch(source, q, grouped && canGroup, media);
  const catalogEmpty = source === CATALOG && q.length >= MIN_QUERY && !search.isFetching && !search.isPlaceholderData && search.data?.pages.at(-1)?.status === 'empty';
  // в каталоге пусто — тот же запрос уходит без источника, и API сам решает, где искать дальше. Только когда набор закончен: на каждой букве он
  // тратил бы лимит чужого сайта
  const fallback = useSearch(catalogEmpty && fallbackCode && trimmed === q && settled === q ? ANYWHERE : '', q, false, media);
  const add = useAddToDiary();
  const addFranchise = useAddSourceFranchise();
  const addCatalogFranchise = useAddFranchise();
  const [adding, setAdding] = useState<string | null>(null);

  const examples = t('search.typer', { returnObjects: true, context: wordsFor(media) }) as string[];
  const ready = q.length >= MIN_QUERY;
  const pages = search.data?.pages ?? [];
  const found = ready && !search.isPlaceholderData && pages.at(-1)?.status === 'ok' && pages.some((p) => p.hits.length > 0);
  // запрос запоминается, когда по нему что-то нашлось
  useEffect(() => { if (found) remember(q); }, [found, q]); // eslint-disable-line react-hooks/exhaustive-deps

  const toDiary = { action: { label: t('search.goDiary'), onClick: () => void navigate(withMedia('/diary', media)) } };
  const onAdd = (hit: Hit) => {
    setAdding(hit.key);
    add.mutate(hit.target, {
      onSuccess: () => toast.success(t('search.added', { name: hit.name }), toDiary),
      onError: (e) => toast.error(addErrorText(t, e)),
      onSettled: () => setAdding(null),
    });
  };
  const onAddGroup = (g: Group) => {
    setAdding(g.key);
    const handlers = {
      onSuccess: (r: { limit_reached: boolean; added: number; existing: number }) => r.limit_reached ? toast.error(t('diary.sheet.limit')) : toast.success(t('search.group.added', { name: g.name, added: r.added, existing: r.existing }), toDiary),
      onError: (e: unknown) => toast.error(addErrorText(t, e)),
      onSettled: () => setAdding(null),
    };
    // франшиза каталога добавляется по её id, франшиза источника — по тайтлу у источника
    if (g.franchiseId != null) addCatalogFranchise.mutate(g.franchiseId, handlers);
    else addFranchise.mutate({ source: g.source, externalId: g.externalId }, handlers);
  };
  const onOpenGroup = (g: Group) => {
    if (g.franchiseId != null) openFranchise(g.franchiseId);
    else openSourceFranchise(g.source, g.externalId);
  };
  const onOpen = (hit: Hit) => {
    if (hit.titleId != null) openTitle(hit.titleId);
    else if (hit.source) openSource(hit.source.code, hit.source.externalId, hit.media);
  };

  return (
    <div>
      <MediaSwitch />
      {/* курсор сразу в строке; на сенсорном экране клавиатура закрыла бы каталог */}
      <div className={styles.searchBar}>
        <SearchField
          focusOnMount={!hasTouch()}
          label={t('search.label')} clearLabel={t('search.clear')} shortcut="/" typer={examples} value={text} onValueChange={setText} maxLength={MAX_QUERY} placeholder={t('search.placeholder')}
          onKeyDown={(e) => { if (e.key === 'Enter' && trimmed.length >= MIN_QUERY) setForced(trimmed); }}
        />
        <VoiceInput kind="search" min={MIN_QUERY} max={MAX_QUERY} apply={(query) => { setText(query); setForced(query); }} />
      </div>
      {trimmed !== '' && (list.length > 0 || canGroup) && (
        <div className={styles.chips} role="group" aria-label={t('search.sources')}>
          {list.length > 0 && <Chip pressed={source === CATALOG} onPressedChange={() => setChosen(CATALOG)}>{t('search.catalog')}</Chip>}
          {list.map((s) => <Chip key={s.code} pressed={s.code === source} onPressedChange={() => setChosen(s.code)}>{s.name}</Chip>)}
          {canGroup && <Chip pressed={grouped} onPressedChange={setGrouped}>{t('search.grouped')}</Chip>}
        </div>
      )}
      {trimmed === '' && (
        <>
          <Recent recent={recent} onPick={(value) => { setText(value); setForced(value); }} />
          {children}
        </>
      )}
      {(ready && search.isPending) || (typing && pages.length === 0) ? <SearchSkeleton /> : null}
      {ready && !search.isPending && (
        <Results
          search={search} q={q} typing={typing} adding={adding} onAdd={onAdd} onOpen={onOpen} onOpenGroup={onOpenGroup} onAddGroup={onAddGroup}
          quietEmpty={source === CATALOG && Boolean(fallbackCode)}
          footer={source === CATALOG && fallbackCode && <div className={styles.deeper}><Button onClick={() => setChosen(fallbackCode)}>{t('search.deeper', { name: fallbackName })}</Button></div>}
        />
      )}
      {catalogEmpty && fallbackCode && (
        <>
          <p className={styles.note} role="status">{t('search.fallback', { name: fallbackName })}</p>
          {fallback.isPending && fallback.fetchStatus !== 'idle' && <SearchSkeleton />}
          {!fallback.isPending && <Results search={fallback} q={q} typing={false} adding={adding} onAdd={onAdd} onOpen={onOpen} onOpenGroup={onOpenGroup} onAddGroup={onAddGroup} />}
        </>
      )}
    </div>
  );
}
