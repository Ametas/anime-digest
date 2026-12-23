import { useTranslation } from '@anime-hub/i18n';
import { Button, SettingRow, Select, SkeletonRows, Switch, toast } from '@anime-hub/ui';
import { useState } from 'react';
import { type Appearance, useAppearance, useSaveAppearance } from './hooks';

const HOLIDAYS = ['auto', 'off', 'newyear', 'defender', 'women', 'victory', 'halloween'] as const;
const SEASONS = ['auto', 'winter', 'spring', 'summer', 'autumn'] as const;

/** Праздник, сезон и сезонные эффекты сайта — для всех пользователей сразу. Личный выбор пользователя сильнее выбора сезона, но не запрета эффектов. */
export function AppearanceForm() {
  const { t } = useTranslation('admin');
  const current = useAppearance();
  if (current.isPending) return <SkeletonRows rows={4} aria-label={t('common.loading')} />;
  if (current.isError) return <p role="alert">{t('look.error')}</p>;
  return <Editor key={current.data.updated_at} initial={current.data} />;
}

function Editor({ initial }: { initial: Appearance }) {
  const { t } = useTranslation('admin');
  const save = useSaveAppearance();
  const [draft, setDraft] = useState<Appearance>({ holiday: initial.holiday, season: initial.season, fx: initial.fx });
  const dirty = draft.holiday !== initial.holiday || draft.season !== initial.season || draft.fx !== initial.fx;
  return (
    <>
      <div>
      <SettingRow title={t('look.holiday.title')} hint={t('look.holiday.hint')}>
        <Select label={t('look.holiday.title')} hideLabel value={draft.holiday} options={HOLIDAYS.map((h) => ({ value: h, label: t(`look.holiday.${h}`) }))} onValueChange={(holiday) => setDraft({ ...draft, holiday })} />
      </SettingRow>
      <SettingRow title={t('look.season.title')} hint={t('look.season.hint')}>
        <Select label={t('look.season.title')} hideLabel value={draft.season} options={SEASONS.map((s) => ({ value: s, label: t(`look.season.${s}`) }))} onValueChange={(season) => setDraft({ ...draft, season })} />
      </SettingRow>
      <SettingRow title={t('look.fx.title')} hint={t('look.fx.hint')}>
        <Switch aria-label={t('look.fx.title')} checked={draft.fx} onCheckedChange={(fx) => setDraft({ ...draft, fx })} />
      </SettingRow>
      </div>
      <Button variant="fill" disabled={!dirty} loading={save.isPending} onClick={() => save.mutate(draft, { onSuccess: () => toast.success(t('look.saved')), onError: () => toast.error(t('look.failed')) })}>{t('look.save')}</Button>
    </>
  );
}
