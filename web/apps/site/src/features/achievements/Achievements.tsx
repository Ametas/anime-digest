import { useTranslation } from '@anime-hub/i18n';
import { Button, Panel, Segmented, Skeleton, SkeletonGroup } from '@anime-hub/ui';
import { useState } from 'react';
import type { MascotVoice } from './mascot';
import { Award, type Item } from './Award';
import { useAchievements } from './hooks';
import styles from './Achievements.module.css';

const filters = ['all', 'unlocked', 'locked', 'secret'] as const;
type Filter = (typeof filters)[number];
const tiers = ['common', 'uncommon', 'rare', 'epic', 'legendary', 'mythic'] as const;

/** В свёрнутом виде показываем по одному примеру каждой редкости: полученный, иначе секретный. */
function showcase(items: Item[]) {
  return tiers.flatMap((tier) => {
    const group = items.filter((a) => a.rarity === tier);
    const first = group.find((a) => a.unlocked) ?? group.find((a) => a.secret) ?? group[0];
    return first ? [first] : [];
  });
}

/** Коллекция за всё время: полученное, закрытое и секретное; фильтры и маскот. */
export function Achievements({ voice = 'witty' }: { voice?: MascotVoice }) {
  const { t } = useTranslation('common');
  const query = useAchievements();
  const [expanded, setExpanded] = useState(false);
  const [filter, setFilter] = useState<Filter>('all');
  const items = query.data?.items ?? [];
  const earned = items.filter((a) => a.unlocked);
  const matches = {
    all: items,
    unlocked: earned,
    locked: items.filter((a) => !a.unlocked && !a.hidden),
    secret: items.filter((a) => a.secret),
  };
  const visible = expanded ? matches[filter] : showcase(items);
  return (
    <Panel title={t('awards.title')} className={styles.panel} aside={t('awards.lifetime')} flow>
      {query.isPending ? (
        <SkeletonGroup aria-label={t('awards.loading')}>
          <ul className={styles.grid}>{Array.from({ length: 6 }, (_, i) => <li key={i}><Skeleton width="100%" height="auto" className={styles.skAward} /></li>)}</ul>
        </SkeletonGroup>
      ) : query.isError ? (
        <Button onClick={() => void query.refetch()}>{t('awards.error')} · {t('retry')}</Button>
      ) : (
        <>
          <div className={styles.tools}>
            <span>{t('awards.count', { earned: earned.length, total: items.length })}</span>
            <Button size="sm" aria-expanded={expanded} onClick={() => { setExpanded(!expanded); setFilter('all'); }}>
              {expanded ? t('awards.less') : t('awards.more', { total: items.length })}
            </Button>
          </div>
          {expanded && <Segmented variant="pills" aria-label={t('awards.filter')} value={filter} onValueChange={setFilter} options={filters.map((value) => ({ value, label: t(`awards.${value}`) }))} />}
          {visible.length > 0 ? <ul className={styles.grid}>{visible.map((item) => <Award voice={voice} key={item.code} item={item} />)}</ul> : <p>{t('awards.empty')}</p>}
        </>
      )}
    </Panel>
  );
}
