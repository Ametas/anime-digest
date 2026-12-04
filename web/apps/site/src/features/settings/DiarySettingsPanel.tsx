import { useTranslation } from '@anime-hub/i18n';
import { Panel, Select, SwitchField } from '@anime-hub/ui';
import { useDiarySettings, useSaveDiarySettings } from '../diary';
import { useSources } from '../search';
import styles from './DiarySettingsPanel.module.css';

const COMMON = '';

/** Настройки дневника: группировка, «только основная история» и предпочтительный источник. Хранит и проверяет всё API; здесь только форма. */
export function DiarySettingsPanel() {
  const { t } = useTranslation('site');
  const settings = useDiarySettings();
  const save = useSaveDiarySettings();
  const sources = useSources();
  if (settings.isPending) return <p role="status">{t('settings.loading')}</p>;
  if (settings.isError) return <p role="alert">{t('settings.error')}</p>;
  const s = settings.data;
  const options = [{ value: COMMON, label: t('settings.diary.sourceCommon') }, ...(sources.data?.sources ?? []).map((x) => ({ value: x.code, label: x.name }))];
  return (
    <Panel title={t('settings.diary.title')}>
      <div className={styles.form}>
        <SwitchField label={t('diary.grouped')} hint={t('settings.diary.groupedHint')} checked={s.group_franchises} disabled={save.isPending} onCheckedChange={(v) => save.mutate({ group_franchises: v })} />
        <SwitchField label={t('settings.diary.mainStory')} hint={t('settings.diary.mainStoryHint')} checked={s.main_story_only} disabled={save.isPending} onCheckedChange={(v) => save.mutate({ main_story_only: v })} />
        {options.length > 1 && (
          <Select label={t('settings.diary.source')} value={s.preferred_source ?? COMMON} options={options} disabled={save.isPending} onValueChange={(v) => save.mutate({ preferred_source: v })} />
        )}
        {save.isError && <p role="alert" className={styles.error}>{t('settings.saveError')}</p>}
      </div>
    </Panel>
  );
}
