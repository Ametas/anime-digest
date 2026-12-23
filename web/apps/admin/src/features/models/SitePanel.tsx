import { useTranslation } from '@anime-hub/i18n';
import { Panel, Select, SettingRow, toast } from '@anime-hub/ui';
import { useArenaSettings, useSetSiteGuard, useSetSiteModel } from '../arena';

/** Значение «без проверки» в списке: у пустой строки в `Select` роль подсказки. */
const OFF = 'off';

/** Какая модель отвечает за маскота в чате «Рекомендаций» и какая проверяет вопросы до неё: обе одни на всех пользователей. Без подключённых моделей выбирать нечего, панели нет. */
export function SitePanel() {
  const { t } = useTranslation('admin');
  const q = useArenaSettings();
  const site = useSetSiteModel();
  const guard = useSetSiteGuard();
  const models = q.data?.models ?? [];
  if (!q.data || models.length === 0) return null;
  const chosen = q.data.site_model;
  const options = models.map((m) => ({ value: m.model, label: m.model }));
  const onError = () => toast.error(t('arena.settings.failed'));
  return (
    <Panel title={t('llm.site.title')} aside={t('llm.site.aside')}>
      <SettingRow title={t('llm.site.label')} hint={t(chosen ? 'llm.site.hint' : 'llm.siteMissing')}>
        <Select
          label={t('llm.site.label')}
          hideLabel
          options={[...(chosen ? [] : [{ value: '', label: t('llm.choose') }]), ...options]}
          value={chosen ?? ''}
          disabled={site.isPending}
          onValueChange={(model) => model && site.mutate(model, { onError })}
        />
      </SettingRow>
      <SettingRow title={t('llm.site.guard')} hint={t(q.data.site_guard ? 'llm.site.guardHint' : 'llm.site.guardOffHint')}>
        <Select
          label={t('llm.site.guard')}
          hideLabel
          options={[{ value: OFF, label: t('llm.site.guardOff') }, ...options]}
          value={q.data.site_guard ?? OFF}
          disabled={guard.isPending}
          onValueChange={(model) => guard.mutate(model === OFF ? null : model, { onError })}
        />
      </SettingRow>
    </Panel>
  );
}
