import { type RefObject, useEffect, useRef, useState } from 'react';

const CONTROL = 'a, button, input, label, textarea, select, [role="combobox"]';
const TEXT_FIELD = 'textarea, select, input:not([type="checkbox"])';
const within = (e: Event, selector: string) => e.target instanceof Element && e.target.closest(selector) !== null;

/**
 * Выбор нескольких строк, как в проводнике. Строка — элемент с `data-pick={ключ}` внутри `list`.
 * Ctrl (⌘) + клик по строке добавляет или снимает её, Shift + клик — всё от прошлой отметки до этой, Ctrl + A — все показанные, Esc снимает выбор.
 * В выборе остаётся только то, что есть в `keys`: ушедшее из списка действие уже не заденет.
 */
export function useSelection(list: RefObject<HTMLElement | null>, keys: readonly string[]) {
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
  const anchor = useRef<string | null>(null);
  const selected = keys.filter((k) => picked.has(k));

  const clear = () => { anchor.current = null; setPicked(new Set()); };
  const pick = (key: string, range: boolean) => {
    const to = keys.indexOf(key);
    if (to < 0) return;
    const from = range && anchor.current !== null ? keys.indexOf(anchor.current) : -1;
    const part = from < 0 ? [key] : keys.slice(Math.min(from, to), Math.max(from, to) + 1);
    const on = !picked.has(key);
    const next = new Set(selected);
    for (const k of part) { if (on) next.add(k); else next.delete(k); }
    anchor.current = key;
    setPicked(next);
  };

  // обработчики видят свежий список без переподписки на каждую отрисовку
  const live = useRef({ pick, clear, all: () => {}, any: false });
  useEffect(() => { live.current = { pick, clear, all: () => setPicked(new Set(keys)), any: selected.length > 0 }; });

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      // иначе Shift выделит текст страницы между двумя кликами
      if (e.shiftKey && within(e, '[data-pick]') && !within(e, TEXT_FIELD)) e.preventDefault();
    };
    const onClick = (e: MouseEvent) => {
      if (!(e.shiftKey || e.ctrlKey || e.metaKey) || within(e, CONTROL) || !(e.target instanceof Element)) return;
      const key = e.target.closest<HTMLElement>('[data-pick]')?.dataset.pick;
      if (key !== undefined) live.current.pick(key, e.shiftKey);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || within(e, TEXT_FIELD) || within(e, '[role="dialog"]')) return;
      if (e.key === 'Escape' && live.current.any) live.current.clear();
      if (e.code === 'KeyA' && (e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey) { e.preventDefault(); live.current.all(); }
    };
    const node = list.current;
    node?.addEventListener('mousedown', onDown);
    node?.addEventListener('click', onClick);
    document.addEventListener('keydown', onKey);
    return () => {
      node?.removeEventListener('mousedown', onDown);
      node?.removeEventListener('click', onClick);
      document.removeEventListener('keydown', onKey);
    };
  }, [list]);

  return { selected, pick, clear };
}
