import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, ChevronRightIcon, Panel } from '@anime-hub/ui';
import { Link } from 'react-router';
import { Award, type Item } from './Award';
import styles from './Achievements.module.css';

export type Shelf = components['schemas']['Shelf'];
type ShelfItem = Shelf['items'][number];

/** Полученная награда с полки профиля в виде, который понимает карточка `Award` (условие чужой секретной награды пустое). */
export function asAward(item: ShelfItem): Item {
  return {
    code: item.code, metric: item.metric ?? 'hidden', goal: item.goal, progress: item.goal, unlocked: true,
    rarity: item.rarity, secret: item.secret, mascot: item.mascot, hidden: false, artwork: item.artwork, artwork_url: item.artwork_url ?? null, hint: null, granted: null,
    reveal: item.title != null ? { title: item.title, condition: item.condition ?? '', replies: item.replies ?? null } : null,
    unlocked_at: item.unlocked_at ?? null,
  };
}

/**
 * Полка достижений в профиле: только полученное, самое редкое сверху. Своя и чужая одним компонентом; полная коллекция с закрытыми
 * и прогрессом — на странице статистики (`Achievements`), ссылка на неё только у владельца.
 */
export function AchievementShelf({ shelf, self, onMore }: { shelf: Shelf; self?: boolean; onMore?: () => void }) {
  const { t } = useTranslation('common');
  const count = t('awards.shelfCount', { earned: shelf.unlocked, total: shelf.total });
  const items = onMore ? shelf.items.slice(0, 3) : shelf.items;
  return (
    <Panel className={styles.shelf} title={t('awards.title')} aside={onMore ? <Button variant="link" size="sm" onClick={onMore}>{count}<ChevronRightIcon /></Button> : count} flow>
      {shelf.items.length > 0 ? (
        <ul className={onMore ? styles.showcase : styles.grid}>{items.map((item) => <Award key={item.code} compact={!!onMore} item={asAward(item)} mascot={shelf.mascot} />)}</ul>
      ) : (
        <p>{t(self ? 'awards.shelfEmptySelf' : 'awards.shelfEmpty')}</p>
      )}
      {self && !onMore && <Button asChild size="sm"><Link to="/stats">{t('awards.collection')}</Link></Button>}
    </Panel>
  );
}
