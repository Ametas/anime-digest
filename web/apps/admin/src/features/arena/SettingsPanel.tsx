import { DigestChoice } from './ConnectionsPanel';
import { useTranslation } from '@anime-hub/i18n';
import { Panel, Select, SettingRow, SkeletonRows, toast } from '@anime-hub/ui';
import { useArenaSettings, useSetEffort, useSetSiteModel } from './hooks';

/** Уровни усилия Claude: чем ниже, тем быстрее и дешевле ответ (меньше размышлений). Пустое значение — умолчание модели. */
export const EFFORTS = ['low', 'medium', 'high', 'xhigh', 'max'] as const;
const DEFAULT = 'default';

/** Настройки арены: модель ИИ-подбора на сайте и усилие Claude по моделям. Усилие действует на новые диалоги; в начатом диалоге оно не меняется, чтобы оценка относилась к одному режиму. */
export function SettingsPanel() {
  const { t } = useTranslation('admin');
  const q = useArenaSettings();
  const set = useSetEffort();
  const site = useSetSiteModel();
  const options = [{ value: DEFAULT, label: t('arena.settings.default') }, ...EFFORTS.map((e) => ({ value: e, label: t(`arena.settings.effort.${e}`) }))];
  const all = q.data?.models ?? [];
  const models = all.filter((m) => m.supports_effort);
  if (q.data && all.length === 0) return null;
  return (
    <Panel title={t('arena.settings.title')} aside={t('arena.settings.aside')}>
      {q.isPending && <SkeletonRows rows={2} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('arena.loadFailed')}</p>}
      {q.data && all.length > 0 && (
        <SettingRow title={t('arena.settings.site')} hint={t(q.data.site_model ? 'arena.settings.siteHint' : 'llm.siteMissing')}>
          <Select
            label={t('arena.settings.site')}
            hideLabel
            options={[...(q.data.site_model ? [] : [{ value: '', label: t('llm.choose') }]), ...all.map((m) => ({ value: m.model, label: m.model }))]}
            value={q.data.site_model ?? ''}
            disabled={site.isPending}
            onValueChange={(model) => model && site.mutate(model, { onError: () => toast(t('arena.settings.failed')) })}
          />
        </SettingRow>
      )}
      <DigestChoice models={all.map((m) => m.model)} />
      {models.map((m) => (
        <SettingRow key={m.model} title={m.model} hint={t('arena.settings.hint')}>
          <Select
            label={t('arena.settings.label', { model: m.model })}
            hideLabel
            options={options}
            value={m.effort ?? DEFAULT}
            disabled={set.isPending}
            onValueChange={(v) => set.mutate({ model: m.model, effort: v === DEFAULT ? null : v }, { onError: () => toast(t('arena.settings.failed')) })}
          />
        </SettingRow>
      ))}
    </Panel>
  );
}
