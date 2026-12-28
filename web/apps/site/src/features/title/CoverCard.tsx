import { useTranslation } from '@anime-hub/i18n';
import { OverlayButton } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { Link } from 'react-router';
import { TitleCover, titlePath } from '../diary';
import { mediaOf } from '../media';
import styles from './TitleScreen.module.css';

export interface CoverCardTitle {
  id: number;
  name: string;
  slug: string;
  kind?: string | null;
  year?: number | null;
  poster_url?: string | null;
  /** Есть только у манги: по нему карточка узнаёт раздел. */
  manga?: object | null;
}

/** Карточка тайтла в ленте страницы: обложка, название, вид и год; целиком — ссылка на страницу тайтла (по ней ходят и поисковики).
 *  `note` — ещё строка под видом и годом (дата премьеры, жанры). `onOpen` — открыть вместо перехода (шторка у вошедшего), `action` — кнопка под названием. */
export function CoverCard({ title, current, order, note, onOpen, action }: { title: CoverCardTitle; current?: boolean; order?: number; note?: string; onOpen?: () => void; action?: ReactNode }) {
  const { t } = useTranslation('site');
  const kind = title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null;
  const meta = [kind, title.year].filter(Boolean).join(' · ');
  return (
    <li className={styles.card} data-current={current || undefined}>
      <div data-zoom className={styles.cardCover}>
        <TitleCover title={title} bare compact />
        {order != null && <span className={styles.order} aria-hidden="true">{order}</span>}
      </div>
      <p className={styles.cardName}>{title.name}</p>
      {meta && <p className={styles.cardMeta}>{meta}</p>}
      {note && <p className={styles.cardMeta}>{note}</p>}
      {onOpen ? <OverlayButton aria-label={title.name} onClick={onOpen} /> : (
        <OverlayButton asChild aria-label={title.name}>
          <Link to={titlePath(title.id, title.slug, mediaOf(title))} aria-current={current ? 'page' : undefined} />
        </OverlayButton>
      )}
      {action && <div className={styles.cardAction}>{action}</div>}
    </li>
  );
}
