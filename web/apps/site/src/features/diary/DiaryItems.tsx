import { Reveal, useGridColumns } from '@anime-hub/ui';
import { useState } from 'react';
import { EntryCard } from './EntryCard';
import { EntryRow } from './EntryRow';
import { FranchiseCard } from './FranchiseCard';
import { FranchiseRow } from './FranchiseRow';
import { FranchiseStrip } from './FranchiseStrip';
import { type GroupedItem, type ListView, rowKey, type ViewMode } from './model';
import cards from './cards.module.css';
import rows from './DiaryList.module.css';

/**
 * Записи списка: обложки или строки, франшизы и записи. Франшиза по нажатию отмечается, а под её строкой сетки
 * выезжает блок на всю ширину со слайдером её тайтлов; второе нажатие сворачивает. Блок встаёт после последней
 * карточки той же строки: число колонок читается из вёрстки (`useGridColumns`).
 */
export function DiaryItems({ items, view, mode }: { items: GroupedItem[]; view: ListView; mode: ViewMode }) {
  const covers = mode === 'covers';
  const [columns, gridRef] = useGridColumns();
  // открытая франшиза и её блок: после закрытия блок остаётся в дереве, пока доигрывает анимацию сворачивания
  const [panel, setPanel] = useState<{ id: number; open: boolean } | null>(null);
  const selected = panel?.open ? panel.id : null;
  const shown = panel?.id ?? null;
  const toggle = (id: number) => setPanel(selected === id ? { id, open: false } : { id, open: true });
  const at = items.findIndex((item) => item.franchise?.id === shown);
  const after = at < 0 ? -1 : Math.min(items.length, (Math.floor(at / columns) + 1) * columns) - 1;
  const nodes = items.flatMap((item, i) => {
    const key = rowKey(item);
    const node = item.franchise
      ? covers
        ? <FranchiseCard key={key} franchise={item.franchise} selected={selected === item.franchise.id} onToggle={() => toggle(item.franchise!.id)} />
        : <FranchiseRow key={key} franchise={item.franchise} selected={selected === item.franchise.id} onToggle={() => toggle(item.franchise!.id)} />
      : item.entry
        ? covers ? <EntryCard key={key} entry={item.entry} /> : <EntryRow key={key} entry={item.entry} showStatus={view.status == null} />
        : null;
    if (i !== after || shown == null) return [node];
    return [node, (
      <li key={`strip-${shown}`} className={cards.panel} ref={(el) => el?.scrollIntoView?.({ block: 'nearest', behavior: 'smooth' })}>
        <Reveal open={panel?.open ?? false} onExited={() => setPanel((p) => (p && !p.open ? null : p))}>
          <FranchiseStrip id={shown} status={view.status ?? null} compact={!covers} />
        </Reveal>
      </li>
    )];
  });
  return <ul ref={gridRef} className={covers ? cards.grid : rows.list}>{nodes}</ul>;
}
