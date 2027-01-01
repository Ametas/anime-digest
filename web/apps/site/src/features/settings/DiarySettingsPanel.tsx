import { useTranslation } from '@anime-hub/i18n';
import { Select, SettingGroup, SettingRow, SkeletonSettings, Switch } from '@anime-hub/ui';
import { useDiarySettings, useSaveDiarySettings } from '../diary';
import { useSources } from '../search';

const COMMON = '';

/** Настройки дневника: группировка, «только основная история» и предпочтительный источник. Хранит и проверяет всё API; здесь только форма. */
export function DiarySettingsPanel() {
  const { t } = useTranslation('site');
  const settings = useDiarySettings();
  const save = useSaveDiarySettings();
  const sources = useSources();
  if (settings.isPending) return <SkeletonSettings rows={3} aria-label={t('settings.loading')} />;
  if (settings.isError) return <p role="alert">{t('settings.error')}</p>;
  const s = settings.data;
  const options = [{ value: COMMON, label: t('settings.diary.sourceCommon') }, ...(sources.data?.sources ?? []).map((x) => ({ value: x.code, label: x.name }))];
  return (
    <>
      <SettingGroup title={t('settings.diary.list')} error={save.isError && t('settings.saveError')}>
        <SettingRow title={t('diary.grouped')} hint={t('settings.diary.groupedHint')}>
          <Switch aria-label={t('diary.grouped')} checked={s.group_franchises} disabled={save.isPending} onCheckedChange={(v) => save.mutate({ group_franchises: v })} />
        </SettingRow>
        <SettingRow title={t('settings.diary.mainStory')} hint={t('settings.diary.mainStoryHint')}>
          <Switch aria-label={t('settings.diary.mainStory')} checked={s.main_story_only} disabled={save.isPending} onCheckedChange={(v) => save.mutate({ main_story_only: v })} />
        </SettingRow>
      </SettingGroup>
      {options.length > 1 && (
        <SettingGroup title={t('settings.diary.catalog')}>
          <SettingRow title={t('settings.diary.source')} hint={t('settings.diary.sourceHint')}>
            <Select label={t('settings.diary.source')} hideLabel value={s.preferred_source ?? COMMON} options={options} disabled={save.isPending} onValueChange={(v) => save.mutate({ preferred_source: v })} />
          </SettingRow>
        </SettingGroup>
      )}
    </>
  );
}
