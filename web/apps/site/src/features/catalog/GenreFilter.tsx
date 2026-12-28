import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, Chip, DownIcon, Popover, SearchField } from '@anime-hub/ui';
import { useState } from 'react';
import styles from './Catalog.module.css';

type ShelfRef = components['schemas']['ShelfRef'];

const GROUPS = ['genre', 'audience', 'theme'] as const;

/** Жанры в панели у кнопки: разделами, с поиском, можно несколько. Применяются кнопкой, а не каждым нажатием: иначе страница менялась бы под руками. */
export function GenreFilter({ genres, chosen, onApply }: { genres: ShelfRef[]; chosen: readonly string[]; onApply: (genres: string[]) => void }) {
  const { t } = useTranslation('site');
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<readonly string[]>(chosen);
  const [q, setQ] = useState('');
  const toggle = (next: boolean) => { setOpen(next); setDraft(chosen); setQ(''); };
  const names = genres.filter((g) => chosen.includes(g.slug)).map((g) => g.name);
  const same = draft.length === chosen.length && draft.every((g) => chosen.includes(g));
  const word = q.trim().toLowerCase();
  const found = genres.filter((g) => g.name.toLowerCase().includes(word));
  const groups = GROUPS.map((group) => ({ group, items: found.filter((g) => g.group === group) })).filter((x) => x.items.length > 0);
  return (
    <Popover
      size="wide"
      label={t('catalog.genres')}
      open={open}
      onOpenChange={toggle}
      trigger={<Button variant={names.length > 0 ? 'fill' : 'outline'}>{names.length > 2 ? t('catalog.filter.genresMany', { first: names[0], count: names.length - 1 }) : names.join(', ') || t('catalog.filter.genres')}<DownIcon /></Button>}
      footer={
        <>
          {draft.length > 0 && <Button size="sm" variant="ghost" onClick={() => setDraft([])}>{t('catalog.filter.clear')}</Button>}
          <Button size="sm" variant="fill" disabled={same} onClick={() => { setOpen(false); onApply([...draft]); }}>{t('catalog.filter.show')}</Button>
        </>
      }
    >
      <SearchField compact label={t('catalog.filter.search')} placeholder={t('catalog.filter.search')} clearLabel={t('catalog.filter.clear')} value={q} onValueChange={setQ} />
      {groups.map(({ group, items }) => (
        <div key={group} role="group" aria-label={t(`catalog.filter.group.${group}`)} className={styles.group}>
          <span aria-hidden="true">{t(`catalog.filter.group.${group}`)}</span>
          <div className={styles.links}>
            {items.map((g) => <Chip key={g.slug} size="sm" pressed={draft.includes(g.slug)} onPressedChange={(on) => setDraft(on ? [...draft, g.slug] : draft.filter((x) => x !== g.slug))}>{g.name}</Chip>)}
          </div>
        </div>
      ))}
      {groups.length === 0 && <p className={styles.muted}>{t('catalog.filter.none')}</p>}
    </Popover>
  );
}
