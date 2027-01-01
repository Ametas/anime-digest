import { useTranslation } from '@anime-hub/i18n';
import { Segmented, SettingGroup, SettingRow, Switch, ThemePicker } from '@anime-hub/ui';
import { useAppearance } from './hooks';
import { fireConfetti } from './lazy';
import { MascotSettings, useMascotName } from './MascotSettings';
import { festOn, LOOKS, SEASONS } from './model';
import { setPrefs, usePrefs } from './prefs';
import { useLookState } from './useLookState';

/**
 * Внешний вид: тема, сезон, эффекты, праздничное оформление, маскот на фоне. Личный выбор хранится на устройстве; запреты администратора
 * (эффекты, принудительный праздник) и системная настройка «уменьшить движение» видны в пояснениях. `onMascot` — маскот открывается отдельным
 * экраном; нет — его настройки стоят здесь же.
 */
export function LookSettings({ onMascot }: { onMascot?: () => void }) {
  const { t } = useTranslation('site');
  const prefs = usePrefs();
  const admin = useAppearance().data;
  const state = useLookState();
  const mascot = useMascotName();
  const holiday = state.holiday;
  const name = holiday ? t(`look.holiday.${holiday.key}.name`) : '';
  const holidayNote = !holiday ? t('look.holidayNone') : t(holiday.ready ? 'look.holidayNow' : 'look.holidayNotReady', { name });
  return (
    <>
      <SettingGroup bare title={t('look.theme.title')}>
        <ThemePicker aria-label={t('look.theme.title')} season={state.season} value={prefs.look} onValueChange={(look) => setPrefs({ look })} options={LOOKS.map((l) => ({ value: l, label: t(`look.theme.${l}`) }))} />
      </SettingGroup>
      <SettingGroup bare title={t('look.season.title')} note={t('look.season.hint')}>
        <Segmented variant="pills" aria-label={t('look.season.title')} value={prefs.season} onValueChange={(season) => setPrefs({ season })} options={(['auto', ...SEASONS] as const).map((s) => ({ value: s, label: t(`look.season.${s}`) }))} />
      </SettingGroup>
      <SettingGroup title={t('look.decor')}>
        <SettingRow title={t('look.fx.title')} hint={t(state.fxForbidden ? 'look.fx.forbidden' : state.reducedMotion ? 'look.fx.reduced' : 'look.fx.hint')}>
          <Switch aria-label={t('look.fx.title')} checked={prefs.fx} onCheckedChange={(fx) => setPrefs({ fx })} />
        </SettingRow>
        <SettingRow title={t('look.fest.title')} hint={holidayNote}>
          <Switch
            aria-label={t('look.fest.title')}
            checked={prefs.fest}
            onCheckedChange={(fest) => { setPrefs({ fest }); if (fest && festOn({ fest }, admin, new Date())) void fireConfetti(); }}
          />
        </SettingRow>
        {onMascot && <SettingRow title={t('look.mascot.title')} hint={mascot} onOpen={onMascot} />}
      </SettingGroup>
      {!onMascot && <MascotSettings titled />}
    </>
  );
}

/** Коротко для списка разделов: тема и сезон. */
export function LookSummary() {
  const { t } = useTranslation('site');
  const { look, season } = usePrefs();
  return `${t(`look.theme.${look}`)}, ${t(`settings.summary.season.${season}`)}`;
}
