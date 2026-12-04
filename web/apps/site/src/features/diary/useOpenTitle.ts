import { useSearchParams } from 'react-router';

const TITLE = 'title';
const FRANCHISE = 'franchise';

/** Какая шторка открыта — хранится в адресе (`?title=` или `?franchise=`): шторку можно открыть с любого экрана, «Назад» её закрывает, ссылкой можно поделиться. */
export function useOpenTitle() {
  const [params, setParams] = useSearchParams();
  const num = (key: string) => { const v = Number(params.get(key)); return Number.isInteger(v) && v > 0 ? v : null; };
  const set = (key: string | null, id?: number) => setParams((prev) => {
    const next = new URLSearchParams(prev);
    next.delete(TITLE); next.delete(FRANCHISE);
    if (key && id != null) next.set(key, String(id));
    return next;
  });
  return {
    titleId: num(TITLE),
    franchiseId: num(FRANCHISE),
    openTitle: (id: number) => set(TITLE, id),
    openFranchise: (id: number) => set(FRANCHISE, id),
    close: () => set(null),
  };
}
