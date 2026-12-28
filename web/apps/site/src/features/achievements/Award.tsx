import type { components } from '@anime-hub/api/site';
import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Medallion, OverlayButton, Progress, Sheet } from '@anime-hub/ui';
import { useRef, useState } from 'react';
import { customReply, type Mascot, reactionKey } from './mascot';
import styles from './Achievements.module.css';

export type Item = components['schemas']['Achievement'];

/** Картинка награды с загруженной иконкой нужного разрешения (128, 256, 512 или 1024); у встроенных иконок ссылки нет. */
const sized = (item: Item, size: number) => (item.artwork_url ? `${item.artwork_url}&size=${size}` : null);

/** Карточка награды: знак, название, условие и прогресс; по нажатию — всплывающая карточка с репликой маскота: хозяина награды, а у остальных — маскота дня. */
export function Award({ item, mascot: today, compact }: { item: Item; compact?: boolean; mascot: Mascot }) {
  const { t, i18n } = useTranslation('common');
  const { number } = useFormat();
  const origin = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  const mascot = item.mascot ?? today;
  // название и условие из правила русские; для других языков перевод лежит в словаре по коду награды
  const rule = (part: 'title' | 'condition') => t(`awards.rule.${item.code}.${part}`, { defaultValue: item.reveal?.[part] ?? '' });
  const name = item.hidden ? t('awards.hidden') : item.reveal ? rule('title') : t(`awards.name.${item.code}`);
  // условие чужой секретной награды не раскрывается, пока зритель не получил такую же
  const condition = item.hidden ? ((i18n.language === 'ru' && item.hint) || t('awards.hint')) : item.reveal ? (item.reveal.condition ? rule('condition') : t('awards.conditionPrivate')) : t(`awards.metric.${item.metric}`);
  const since = item.unlocked && item.unlocked_at ? new Intl.DateTimeFormat(i18n.language, { day: 'numeric', month: 'long', year: 'numeric' }).format(new Date(item.unlocked_at)) : null;
  const label = t(`awards.rarity.${item.rarity}`);
  const medal = { artwork: item.artwork, label, tone: item.rarity, mystery: item.hidden, dim: !item.unlocked && !item.hidden };
  const status = item.unlocked ? <b>{since ? t('awards.earnedAt', { date: since }) : t('awards.earned')}</b> : !item.hidden && (
    <div className={styles.progress}>
      {t('awards.progress', { value: number(item.progress), goal: number(item.goal) })}
      <Progress aria-label={name} value={100 * item.progress / item.goal} />
    </div>
  );
  return (
    <li className={compact ? styles.preview : styles.card}>
      <Medallion {...medal} artworkUrl={sized(item, 256)} compact={compact} diskRef={origin} motion="preview" />
      {!compact && <><strong>{name}</strong><span>{condition}</span>{status}</>}
      <OverlayButton aria-label={t('awards.open', { name, label })} aria-haspopup="dialog" onClick={() => setOpen(true)} />
      <Sheet open={open} onOpenChange={setOpen} variant="popup" title={name} closeLabel={t('close')}>
        <div className={styles.detail}>
          <Medallion {...medal} artworkUrl={sized(item, 512)} origin={origin} motion="reveal" />
          <strong>{name}</strong>
          <span>{condition}{item.unlocked && !item.reveal && ` · ${number(item.goal)}`}</span>
          {status}
          <div className={styles.reply}>
            <b>{t(`mascots.${mascot}.name`)}</b>
            <p>{customReply(item, mascot, i18n.language) ?? t(reactionKey(item, mascot))}</p>
          </div>
        </div>
      </Sheet>
    </li>
  );
}
