import type { components } from '@anime-hub/api/site';
import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, Medallion, OverlayButton, Sheet, Panel, Progress, Segmented, SkeletonRows } from '@anime-hub/ui';
import { useRef, useState } from 'react';
import { reactionKey, type MascotVoice } from './mascot';
import { useAchievements } from './hooks';
import styles from './Achievements.module.css';

type Item = components['schemas']['Achievement'];
const filters = ['all', 'unlocked', 'locked', 'secret'] as const;
type Filter = (typeof filters)[number];
const tiers = ['common', 'uncommon', 'rare', 'epic', 'legendary', 'mythic'] as const;

/** В свёрнутом виде показываем по одному примеру каждой редкости. */
function showcase(items: Item[]) {
  return tiers.flatMap((tier) => {
    const group = items.filter((a) => a.rarity === tier);
    const first = group.find((a) => a.secret) ?? group.find((a) => a.code === 'first_credits' || a.code === 'habit') ?? group[0];
    return first ? [first] : [];
  });
}

function Award({ item, voice }: { item: Item; voice: MascotVoice }) {
  const { t } = useTranslation('common');
  const { number } = useFormat();
  const origin = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  const name = item.hidden ? t('awards.hidden') : item.reveal?.title ?? t(`awards.name.${item.code}`);
  const condition = item.hidden ? t('awards.hint') : item.reveal?.condition ?? t(`awards.metric.${item.metric}`);
  const label = t(`awards.rarity.${item.rarity}`);
  const medal = { artwork: item.artwork, label, tone: item.rarity, mystery: item.hidden, dim: !item.unlocked && !item.hidden };
  const status = item.unlocked ? <b>{t('awards.earned')}</b> : !item.hidden && (
    <div className={styles.progress}>
      {t('awards.progress', { value: number(item.progress), goal: number(item.goal) })}
      <Progress aria-label={name} value={100 * item.progress / item.goal} />
    </div>
  );
  return (
    <li className={styles.card}>
      <Medallion {...medal} diskRef={origin} motion="preview" />
      <strong>{name}</strong>
      <span>{condition}</span>
      {status}
      <OverlayButton aria-label={t('awards.open', { name, label })} aria-haspopup="dialog" onClick={() => setOpen(true)} />
      <Sheet open={open} onOpenChange={setOpen} variant="popup" title={name} closeLabel={t('close')}>
        <div className={styles.detail}>
          <Medallion {...medal} origin={origin} returning={!open} motion="reveal" />
          <strong>{name}</strong>
          <span>{condition}{item.unlocked && !item.secret && ` · ${number(item.goal)}`}</span>
          {status}
          <div className={styles.reply}>
            <b>{t('awards.mascot')}</b>
            <p>{t(reactionKey(item, voice))}</p>
          </div>
        </div>
      </Sheet>
    </li>
  );
}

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
      {query.isPending ? <SkeletonRows rows={2} aria-label={t('awards.loading')} /> : query.isError ? (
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
