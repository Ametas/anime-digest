import { useTranslation } from '@anime-hub/i18n';
import { Select, SettingRow, SkeletonSettings, Switch } from '@anime-hub/ui';
import { useDiarySettings, useSaveDiarySettings } from '../diary';
import { useSources } from '../search';
import styles from './DiarySettingsPanel.module.css';

const COMMON = '';

/** Настройки дневника строками: группировка, «только основная история» и предпочтительный источник. Хранит и проверяет всё API; здесь только форма. */
export function DiarySettingsPanel() {
  const { t } = useTranslation('site');
  const settings = useDiarySettings();
  const save = useSaveDiarySettings();
  const sources = useSources();
  if (settings.isPending) return <SkeletonSettings rows={5} aria-label={t('settings.loading')} />;
  if (settings.isError) return <p role="alert">{t('settings.error')}</p>;
  const s = settings.data;
  const options = [{ value: COMMON, label: t('settings.diary.sourceCommon') }, ...(sources.data?.sources ?? []).map((x) => ({ value: x.code, label: x.name }))];
  return (
    <>
      <SettingRow title={t('diary.grouped')} hint={t('settings.diary.groupedHint')}>
        <Switch aria-label={t('diary.grouped')} checked={s.group_franchises} disabled={save.isPending} onCheckedChange={(v) => save.mutate({ group_franchises: v })} />
      </SettingRow>
      <SettingRow title={t('settings.diary.mainStory')} hint={t('settings.diary.mainStoryHint')}>
        <Switch aria-label={t('settings.diary.mainStory')} checked={s.main_story_only} disabled={save.isPending} onCheckedChange={(v) => save.mutate({ main_story_only: v })} />
      </SettingRow>
      {options.length > 1 && (
        <SettingRow title={t('settings.diary.source')} hint={t('settings.diary.sourceHint')}>
          <Select label={t('settings.diary.source')} hideLabel value={s.preferred_source ?? COMMON} options={options} disabled={save.isPending} onValueChange={(v) => save.mutate({ preferred_source: v })} />
        </SettingRow>
      )}
      {save.isError && <p role="alert" className={styles.error}>{t('settings.saveError')}</p>}
    </>
  );
}
