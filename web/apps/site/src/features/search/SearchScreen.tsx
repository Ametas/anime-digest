import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Chip, SearchField, toast, useDebounce } from '@anime-hub/ui';
import { useEffect, useState } from 'react';
import { useNavigate } from 'react-router';
import { useOpenTitle } from '../diary/useOpenTitle';
import { useAddSourceFranchise, useAddToDiary, useSearch, useSources } from './hooks';
import { CATALOG, type Group, type Hit, MAX_QUERY, MIN_QUERY } from './model';
import { Results } from './Results';
import { SearchSkeleton } from './SearchSkeleton';
import { Suggestions } from './Suggestions';
import { useRecent } from './useRecent';
import styles from './SearchScreen.module.css';

/** Пауза после последней нажатой клавиши, по истечении которой запрос уходит. Короче нельзя: каждая буква тратила бы лимит источника. */
const TYPING_PAUSE_MS = 700;

/** Тексты ошибок добавления: лимит тарифа и «слишком много запросов» отличаем от остальных. */
function addErrorText(t: (key: string) => string, e: unknown) {
  if (e instanceof ApiError && e.code === 'limit_exceeded') return t('search.limit');
  if (e instanceof ApiError && (e.code === 'rate_limited' || e.status === 429)) return t('search.rateLimited');
  return t('search.addError');
}

/**
 * Экран поиска: строка (запрос уходит после паузы в наборе или по Enter), чипы источников и режим «по франшизам», подсказки, результаты,
 * добавление в дневник и открытие тайтла или франшизы в боковой шторке. Лимиты и допуск источников решает API.
 */
export function SearchScreen() {
  const { t } = useTranslation('site');
  const navigate = useNavigate();
  const { openTitle, openSource, openSourceFranchise } = useOpenTitle();
  const sources = useSources();
  const [text, setText] = useState('');
  const [forced, setForced] = useState<string | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const [grouped, setGrouped] = useState(false);
  const trimmed = text.trim();
  const paused = useDebounce(trimmed, TYPING_PAUSE_MS);
  // Enter отправляет запрос сразу; пока текст тот же, пауза не нужна
  const q = forced === trimmed ? trimmed : paused;
  const typing = trimmed !== q && trimmed.length >= MIN_QUERY;
  const [recent, remember] = useRecent();
  const list = sources.data?.sources ?? [];
  // без живых источников остаётся свой каталог: сайт не решает, есть ли поиск, это сообщает API
  const source = chosen ?? sources.data?.default_source ?? (sources.isSuccess ? CATALOG : '');
  const canGroup = source !== CATALOG && (list.find((s) => s.code === source)?.capabilities?.franchises ?? false);
  const search = useSearch(source, q, grouped && canGroup);
  const add = useAddToDiary();
  const addFranchise = useAddSourceFranchise();
  const [adding, setAdding] = useState<string | null>(null);

  const examples = t('search.typer', { returnObjects: true }) as string[];
  const ready = q.length >= MIN_QUERY;
  const pages = search.data?.pages ?? [];
  const found = ready && pages.at(-1)?.status === 'ok' && pages.some((p) => p.hits.length > 0);
  // запрос запоминается, когда по нему что-то нашлось
  useEffect(() => { if (found) remember(q); }, [found, q]); // eslint-disable-line react-hooks/exhaustive-deps

  const toDiary = { action: { label: t('search.goDiary'), onClick: () => void navigate('/diary') } };
  const onAdd = (hit: Hit) => {
    setAdding(hit.key);
    add.mutate(hit.target, {
      onSuccess: () => toast(t('search.added', { name: hit.name }), toDiary),
      onError: (e) => toast(addErrorText(t, e)),
      onSettled: () => setAdding(null),
    });
  };
  const onAddGroup = (g: Group) => {
    setAdding(g.key);
    addFranchise.mutate({ source: g.source, externalId: g.externalId }, {
      onSuccess: (r) => toast(r.limit_reached ? t('diary.sheet.limit') : t('search.group.added', { name: g.name, added: r.added, existing: r.existing }), r.limit_reached ? undefined : toDiary),
      onError: (e) => toast(addErrorText(t, e)),
      onSettled: () => setAdding(null),
    });
  };
  const onOpen = (hit: Hit) => {
    if (hit.titleId != null) openTitle(hit.titleId);
    else if (hit.source) openSource(hit.source.code, hit.source.externalId);
  };

  return (
    <div>
      <SearchField
        label={t('search.label')} clearLabel={t('search.clear')} shortcut="/" typer={examples} value={text} onValueChange={setText} maxLength={MAX_QUERY} placeholder={t('search.placeholder')}
        onKeyDown={(e) => { if (e.key === 'Enter' && trimmed.length >= MIN_QUERY) setForced(trimmed); }}
      />
      {(list.length > 1 || canGroup) && (
        <div className={styles.chips} role="group" aria-label={t('search.sources')}>
          {list.length > 1 && list.map((s) => <Chip key={s.code} pressed={s.code === source} onPressedChange={() => setChosen(s.code)}>{s.name}</Chip>)}
          {canGroup && <Chip pressed={grouped} onPressedChange={setGrouped}>{t('search.grouped')}</Chip>}
        </div>
      )}
      {!ready && !typing && <Suggestions recent={recent} onPick={setText} />}
      {(ready && search.isPending) || (typing && pages.length === 0) ? <SearchSkeleton /> : null}
      {ready && !search.isPending && (
        <Results search={search} q={q} typing={typing} adding={adding} onAdd={onAdd} onOpen={onOpen} onOpenGroup={(g) => openSourceFranchise(g.source, g.externalId)} onAddGroup={onAddGroup} />
      )}
    </div>
  );
}
