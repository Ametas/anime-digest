import { useTranslation } from '@anime-hub/i18n';
import { Panel, Select, SettingRow, toast } from '@anime-hub/ui';
import { useArenaSettings, useSetSiteModel } from '../arena';

/** Какая модель отвечает за маскота в чате «Рекомендаций»: одна на всех пользователей. Без подключённых моделей выбирать нечего, панели нет. */
export function SitePanel() {
  const { t } = useTranslation('admin');
  const q = useArenaSettings();
  const site = useSetSiteModel();
  const models = q.data?.models ?? [];
  if (!q.data || models.length === 0) return null;
  const chosen = q.data.site_model;
  return (
    <Panel title={t('llm.site.title')} aside={t('llm.site.aside')}>
      <SettingRow title={t('llm.site.label')} hint={t(chosen ? 'llm.site.hint' : 'llm.siteMissing')}>
        <Select
          label={t('llm.site.label')}
          hideLabel
          options={[...(chosen ? [] : [{ value: '', label: t('llm.choose') }]), ...models.map((m) => ({ value: m.model, label: m.model }))]}
          value={chosen ?? ''}
          disabled={site.isPending}
          onValueChange={(model) => model && site.mutate(model, { onError: () => toast.error(t('arena.settings.failed')) })}
        />
      </SettingRow>
    </Panel>
  );
}
