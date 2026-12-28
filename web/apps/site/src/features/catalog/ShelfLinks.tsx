import type { components } from '@anime-hub/api/site';
import { Button } from '@anime-hub/ui';
import { Link } from 'react-router';
import type { Media } from '../media';
import { type ShelfKind, shelfPath } from './paths';
import styles from './Catalog.module.css';

type ShelfRef = components['schemas']['ShelfRef'];

/** Ссылки на полки в ряд. */
export function ShelfLinks({ media, kind, items, label }: { media: Media; kind: ShelfKind; items: ShelfRef[]; label: string }) {
  if (items.length === 0) return null;
  return (
    <nav aria-label={label} className={styles.links}>
      {items.map((s) => <Button key={s.slug} asChild size="sm"><Link to={shelfPath(media, kind, s.slug)}>{s.name}</Link></Button>)}
    </nav>
  );
}
