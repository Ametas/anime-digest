import { useLocation, useNavigate, useSearchParams } from 'react-router';
import type { Media } from '../media/model';

const TITLE = 'title';
const FRANCHISE = 'franchise';
/** Карточка тайтла источника (его ещё нет в каталоге): `?src=<источник>:<идентификатор>`. */
const SOURCE = 'src';
/** Состав франшизы у источника: `?sfr=<источник>:<идентификатор>`. */
const SOURCE_FRANCHISE = 'sfr';

const SHEETS = [TITLE, FRANCHISE, SOURCE, SOURCE_FRANCHISE];

/** Шторку открыли из другой шторки: прошлая запись истории — она. Пометка лежит в состоянии записи, поэтому переживает перезагрузку. */
export const cameFromSheet = (state: unknown) => (state as { fromSheet?: boolean } | null)?.fromSheet === true;

export interface SourceRef {
  source: string;
  externalId: string;
  media: Media;
}

/** Номера аниме и манги у источника пересекаются, поэтому у манги в адресе есть приставка: `manga:shikimori:2`. */
const MANGA = 'manga:';

const parseRef = (raw: string | null): SourceRef | null => {
  const media: Media = raw?.startsWith(MANGA) ? 'manga' : 'anime';
  const ref = media === 'manga' ? raw!.slice(MANGA.length) : (raw ?? '');
  const i = ref.indexOf(':');
  return i > 0 && i < ref.length - 1 ? { source: ref.slice(0, i), externalId: ref.slice(i + 1), media } : null;
};

/** Какая шторка открыта — хранится в адресе (`?title=`, `?franchise=`, `?src=` или `?sfr=`): шторку можно открыть с любого экрана, «Назад» её закрывает, ссылкой можно поделиться. */
export function useOpenTitle() {
  const [params, setParams] = useSearchParams();
  const { state } = useLocation();
  const navigate = useNavigate();
  const open = SHEETS.some((k) => params.has(k));
  const num = (key: string) => { const v = Number(params.get(key)); return Number.isInteger(v) && v > 0 ? v : null; };
  const set = (key: string | null, value?: string) => setParams((prev) => {
    const next = new URLSearchParams(prev);
    for (const k of SHEETS) next.delete(k);
    if (key && value) next.set(key, value);
    return next;
  }, { state: key && open ? { fromSheet: true } : null });
  return {
    /** Вернуться к прошлой шторке; нет её — нет и действия. */
    back: open && cameFromSheet(state) ? () => void navigate(-1) : undefined,
    titleId: num(TITLE),
    franchiseId: num(FRANCHISE),
    sourceRef: parseRef(params.get(SOURCE)),
    sourceFranchiseRef: parseRef(params.get(SOURCE_FRANCHISE)),
    openTitle: (id: number) => set(TITLE, String(id)),
    openFranchise: (id: number) => set(FRANCHISE, String(id)),
    openSource: (source: string, externalId: string, media: Media = 'anime') => set(SOURCE, `${media === 'manga' ? MANGA : ''}${source}:${externalId}`),
    openSourceFranchise: (source: string, externalId: string) => set(SOURCE_FRANCHISE, `${source}:${externalId}`),
    close: () => set(null),
  };
}
