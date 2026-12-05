import { useSearchParams } from 'react-router';

const TITLE = 'title';
const FRANCHISE = 'franchise';
/** Карточка тайтла источника (его ещё нет в каталоге): `?src=<источник>:<идентификатор>`. */
const SOURCE = 'src';
/** Состав франшизы у источника: `?sfr=<источник>:<идентификатор>`. */
const SOURCE_FRANCHISE = 'sfr';

export interface SourceRef {
  source: string;
  externalId: string;
}

const parseRef = (raw: string | null): SourceRef | null => {
  const i = raw ? raw.indexOf(':') : -1;
  return raw && i > 0 && i < raw.length - 1 ? { source: raw.slice(0, i), externalId: raw.slice(i + 1) } : null;
};

/** Какая шторка открыта — хранится в адресе (`?title=`, `?franchise=`, `?src=` или `?sfr=`): шторку можно открыть с любого экрана, «Назад» её закрывает, ссылкой можно поделиться. */
export function useOpenTitle() {
  const [params, setParams] = useSearchParams();
  const num = (key: string) => { const v = Number(params.get(key)); return Number.isInteger(v) && v > 0 ? v : null; };
  const set = (key: string | null, value?: string) => setParams((prev) => {
    const next = new URLSearchParams(prev);
    for (const k of [TITLE, FRANCHISE, SOURCE, SOURCE_FRANCHISE]) next.delete(k);
    if (key && value) next.set(key, value);
    return next;
  });
  return {
    titleId: num(TITLE),
    franchiseId: num(FRANCHISE),
    sourceRef: parseRef(params.get(SOURCE)),
    sourceFranchiseRef: parseRef(params.get(SOURCE_FRANCHISE)),
    openTitle: (id: number) => set(TITLE, String(id)),
    openFranchise: (id: number) => set(FRANCHISE, String(id)),
    openSource: (source: string, externalId: string) => set(SOURCE, `${source}:${externalId}`),
    openSourceFranchise: (source: string, externalId: string) => set(SOURCE_FRANCHISE, `${source}:${externalId}`),
    close: () => set(null),
  };
}
