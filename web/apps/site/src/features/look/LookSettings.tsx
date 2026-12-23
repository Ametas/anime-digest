import { useTranslation } from '@anime-hub/i18n';
import { Badge, ContrastIcon, MoonIcon, Segmented, Select, SettingRow, SunIcon, Switch, ThemePicker } from '@anime-hub/ui';
import { fireConfetti } from './lazy';
import { BASE_POSE, MASCOTS } from './mascots';
import { useAppearance } from './hooks';
import { festOn, LOOKS, type Look, SEASONS } from './model';
import { setPrefs, usePrefs } from './prefs';
import { useLookState } from './useLookState';

const ICONS: Record<Look, React.ReactNode> = { light: <SunIcon />, night: <MoonIcon />, amoled: <ContrastIcon /> };

/**
 * Строки настроек вида: тема, сезонные эффекты, праздничное оформление, маскот на фоне, сезон. Личный выбор хранится на устройстве; запреты администратора
 * (эффекты, принудительный сезон и праздник) и системная настройка «уменьшить движение» видны в пояснениях. «Персональные рекомендации» — заготовка:
 * рекомендаций пока нет.
 */
export function LookSettings() {
  const { t } = useTranslation('site');
  const prefs = usePrefs();
  const admin = useAppearance().data;
  const state = useLookState();
  const mascot = MASCOTS.find((m) => m.id === prefs.mascot);
  const holiday = state.holiday;
  const holidayName = holiday ? t(`look.holiday.${holiday.key}.name`) : '';
  const holidayNote = !holiday ? t('look.holidayNone') : holiday.ready ? t('look.holidayNow', { name: holidayName }) : t('look.holidayNotReady', { name: holidayName });
  return (
    <>
      <SettingRow title={t('look.recommend.title')} hint={t('look.recommend.hint')} badge={<Badge tone="off">{t('look.soon')}</Badge>}>
        <Switch aria-label={t('look.recommend.title')} checked disabled />
      </SettingRow>
      <SettingRow title={t('look.theme.title')} hint={t('look.theme.hint')}>
        <ThemePicker aria-label={t('look.theme.title')} value={prefs.look} onValueChange={(look) => setPrefs({ look })} options={LOOKS.map((l) => ({ value: l, label: t(`look.theme.${l}`), icon: ICONS[l] }))} />
      </SettingRow>
      <SettingRow title={t('look.fx.title')} hint={`${t('look.fx.hint')}${state.fxForbidden ? ` ${t('look.fx.forbidden')}` : ''}${state.reducedMotion ? ` ${t('look.fx.reduced')}` : ''}`}>
        <Switch aria-label={t('look.fx.title')} checked={prefs.fx} onCheckedChange={(fx) => setPrefs({ fx })} />
      </SettingRow>
      <SettingRow title={t('look.fest.title')} hint={`${t('look.fest.hint')} ${holidayNote}`}>
        <Switch
          aria-label={t('look.fest.title')}
          checked={prefs.fest}
          onCheckedChange={(fest) => { setPrefs({ fest }); if (fest && festOn({ fest }, admin, new Date())) void fireConfetti(); }}
        />
      </SettingRow>
      <SettingRow title={t('look.mascot.title')} hint={t('look.mascot.hint')}>
        <Switch aria-label={t('look.mascot.title')} checked={prefs.mascotOn} onCheckedChange={(mascotOn) => setPrefs({ mascotOn })} />
      </SettingRow>
      {prefs.mascotOn && (
        <SettingRow title={t('look.mascot.which')}>
          <Select
            label={t('look.mascot.which')}
            hideLabel
            value={prefs.mascot}
            onValueChange={(id) => setPrefs({ mascot: id, pose: 'auto' })}
            options={[{ value: 'daily', label: t('look.mascot.daily') }, ...MASCOTS.map((m) => ({ value: m.id, label: t(`look.mascot.names.${m.id}`) }))]}
          />
        </SettingRow>
      )}
      {prefs.mascotOn && mascot && mascot.poses.length > 1 && (
        <SettingRow title={t('look.mascot.pose')}>
          <Select
            label={t('look.mascot.pose')}
            hideLabel
            value={prefs.pose}
            onValueChange={(pose) => setPrefs({ pose })}
            options={['auto', ...mascot.poses.map((p) => p.id)].map((p) => ({ value: p, label: t(p === 'auto' || p === BASE_POSE ? `look.mascot.poses.${p}` : `look.mascot.poses.${mascot.id}.${p}`) }))}
          />
        </SettingRow>
      )}
      {prefs.mascotOn && (
        <SettingRow title={t('look.mascot.eyes.title')} hint={t('look.mascot.eyes.hint')}>
          <Switch aria-label={t('look.mascot.eyes.title')} checked={prefs.eyesTheme} onCheckedChange={(eyesTheme) => setPrefs({ eyesTheme })} />
        </SettingRow>
      )}
      <SettingRow title={t('look.season.title')} hint={t('look.season.hint')}>
        <Segmented aria-label={t('look.season.title')} value={prefs.season} onValueChange={(season) => setPrefs({ season })} options={(['auto', ...SEASONS] as const).map((s) => ({ value: s, label: t(`look.season.${s}`) }))} />
      </SettingRow>
    </>
  );
}
