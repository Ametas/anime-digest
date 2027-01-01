import { useTranslation } from '@anime-hub/i18n';
import { ChoiceCards, ScheduleIcon, Segmented, SettingGroup, SettingRow, Switch } from '@anime-hub/ui';
import type { CSSProperties } from 'react';
import { BASE_POSE, MASCOTS, thumbOf } from './mascots';
import styles from './MascotSettings.module.css';
import { setPrefs, usePrefs } from './prefs';

const DAILY = 'daily';

/** Кто сейчас на фоне — словами: имя, «каждый день новый» или «выключен». */
export function useMascotName(): string {
  const { t } = useTranslation('site');
  const { mascot, mascotOn } = usePrefs();
  return !mascotOn ? t('look.mascot.off') : mascot === DAILY ? t('look.mascot.daily') : t(`look.mascot.names.${mascot}`);
}

/** Маскот на фоне: включить, выбрать по картинке, поза (у кого она не одна) и цвет глаз. `titled` — часть раздела, со своим заголовком. */
export function MascotSettings({ titled }: { titled?: boolean }) {
  const { t } = useTranslation('site');
  const prefs = usePrefs();
  const mascot = MASCOTS.find((m) => m.id === prefs.mascot);
  const off = !prefs.mascotOn;
  const tiles = [
    { value: DAILY, label: t('look.mascot.daily'), content: <><span className={styles.daily} aria-hidden="true"><ScheduleIcon /></span>{t('look.mascot.daily')}</> },
    ...MASCOTS.map((m) => {
      const label = t(`look.mascot.names.${m.id}`);
      return { value: m.id, label, content: <><span className={styles.figure} style={{ '--mascot': `url("${thumbOf(m)}")` } as CSSProperties} aria-hidden="true" />{label}</> };
    }),
  ];
  return (
    <>
      <SettingGroup title={titled && t('look.mascot.group')}>
        <SettingRow title={t('look.mascot.title')} hint={t('look.mascot.hint')}>
          <Switch aria-label={t('look.mascot.title')} checked={prefs.mascotOn} onCheckedChange={(mascotOn) => setPrefs({ mascotOn })} />
        </SettingRow>
      </SettingGroup>
      <SettingGroup bare disabled={off} title={t('look.mascot.which')}>
        <ChoiceCards layout="tiles" aria-label={t('look.mascot.which')} value={prefs.mascot} options={tiles} onValueChange={(id) => setPrefs({ mascot: id, pose: 'auto' })} />
      </SettingGroup>
      {mascot && mascot.poses.length > 1 && (
        <SettingGroup bare disabled={off} title={t('look.mascot.pose')}>
          <Segmented
            variant="pills"
            aria-label={t('look.mascot.pose')}
            value={prefs.pose}
            onValueChange={(pose) => setPrefs({ pose })}
            options={['auto', ...mascot.poses.map((p) => p.id)].map((p) => ({ value: p, label: t(p === 'auto' || p === BASE_POSE ? `look.mascot.poses.${p}` : `look.mascot.poses.${mascot.id}.${p}`) }))}
          />
        </SettingGroup>
      )}
      <SettingGroup disabled={off}>
        <SettingRow title={t('look.mascot.eyes.title')} hint={t('look.mascot.eyes.hint')}>
          <Switch aria-label={t('look.mascot.eyes.title')} checked={prefs.eyesTheme} onCheckedChange={(eyesTheme) => setPrefs({ eyesTheme })} />
        </SettingRow>
      </SettingGroup>
    </>
  );
}
