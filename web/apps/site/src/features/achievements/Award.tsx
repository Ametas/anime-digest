import type { components } from '@anime-hub/api/site';
import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Medallion, OverlayButton, Progress, Sheet } from '@anime-hub/ui';
import { useRef, useState } from 'react';
import { customReply, reactionKey, type MascotVoice } from './mascot';
import styles from './Achievements.module.css';

export type Item = components['schemas']['Achievement'];

/** Картинка награды с загруженной иконкой нужного разрешения (128, 256, 512 или 1024); у встроенных иконок ссылки нет. */
const sized = (item: Item, size: number) => (item.artwork_url ? `${item.artwork_url}?size=${size}` : null);

/** Карточка награды: знак, название, условие и прогресс; по нажатию — всплывающая карточка с репликой маскота. */
export function Award({ item, voice }: { item: Item; voice: MascotVoice }) {
  const { t, i18n } = useTranslation('common');
  const { number } = useFormat();
  const origin = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  const name = item.hidden ? t('awards.hidden') : item.reveal?.title ?? t(`awards.name.${item.code}`);
  // условие чужой секретной награды не раскрывается, пока зритель не получил такую же
  const condition = item.hidden ? (item.hint ?? t('awards.hint')) : item.reveal ? (item.reveal.condition || t('awards.conditionPrivate')) : t(`awards.metric.${item.metric}`);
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
    <li className={styles.card}>
      <Medallion {...medal} artworkUrl={sized(item, 256)} diskRef={origin} motion="preview" />
      <strong>{name}</strong>
      <span>{condition}</span>
      {status}
      <OverlayButton aria-label={t('awards.open', { name, label })} aria-haspopup="dialog" onClick={() => setOpen(true)} />
      <Sheet open={open} onOpenChange={setOpen} variant="popup" title={name} closeLabel={t('close')}>
        <div className={styles.detail}>
          <Medallion {...medal} artworkUrl={sized(item, 512)} origin={origin} returning={!open} motion="reveal" />
          <strong>{name}</strong>
          <span>{condition}{item.unlocked && !item.secret && ` · ${number(item.goal)}`}</span>
          {status}
          <div className={styles.reply}>
            <b>{t('awards.mascot')}</b>
            <p>{customReply(item, voice) ?? t(reactionKey(item, voice))}</p>
          </div>
        </div>
      </Sheet>
    </li>
  );
}
