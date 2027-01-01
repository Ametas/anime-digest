import { useTranslation } from '@anime-hub/i18n';
import { SettingRow, Switch } from '@anime-hub/ui';
import { useChoice, useChoose } from './useChoice';

/** «Считать мои посещения»: один переключатель для настроек и страницы приватности. */
export function CountingRow() {
  const { t } = useTranslation('site');
  const choice = useChoice();
  const choose = useChoose();
  // пока ответ на переключение не пришёл, показываем выбранное
  const counted = choose.isPending ? choose.variables : (choice.data?.counted ?? false);
  const failed = choice.isError || choose.isError;
  return (
    <SettingRow title={t('visits.privacy.switch')} hint={<>{t('visits.privacy.switchHint')}{failed && <span role="alert"> {t('visits.error')}</span>}</>}>
      <Switch aria-label={t('visits.privacy.switch')} checked={counted} disabled={!choice.data || choose.isPending} onCheckedChange={(on) => choose.mutate(on)} />
    </SettingRow>
  );
}
