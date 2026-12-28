import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { useState } from 'react';
import { Link } from 'react-router';
import type { Media } from '../media';
import { type ShelfKind, shelfPath } from './paths';
import styles from './Catalog.module.css';

type ShelfRef = components['schemas']['ShelfRef'];

/** Ссылки на полки в ряд. Длинный список свёрнут до `limit`, остальное открывает кнопка. `current` — полка, на которой мы уже стоим. */
export function ShelfLinks({ media, kind, items, limit, current, label }: { media: Media; kind: ShelfKind; items: ShelfRef[]; limit: number; current?: string | null; label: string }) {
  const { t } = useTranslation('site');
  const [all, setAll] = useState(false);
  if (items.length === 0) return null;
  const shown = all ? items : items.slice(0, limit);
  return (
    <nav aria-label={label} className={styles.links}>
      {shown.map((s) => (
        <Button key={s.slug} asChild size="sm" variant={s.slug === current ? 'fill' : 'outline'}>
          <Link to={shelfPath(media, kind, s.slug)} aria-current={s.slug === current ? 'page' : undefined}>{s.name}</Link>
        </Button>
      ))}
      {items.length > limit && (
        <Button variant="link" size="sm" aria-expanded={all} onClick={() => setAll((v) => !v)}>
          {all ? t('catalog.less') : t('catalog.more', { count: items.length - limit })}
        </Button>
      )}
    </nav>
  );
}
