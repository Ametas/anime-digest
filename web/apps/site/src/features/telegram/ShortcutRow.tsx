import { useTranslation } from '@anime-hub/i18n';
import { Button, SettingRow } from '@anime-hub/ui';
import { useHomeShortcut } from './useHomeShortcut';

/** Строка настроек: поставить миниапп ярлыком на главный экран. Видна только там, где Telegram это умеет. */
export function ShortcutRow() {
  const { t } = useTranslation('site');
  const { offered, add } = useHomeShortcut();
  if (!offered) return null;
  return (
    <SettingRow title={t('telegram.shortcut.title')} hint={t('telegram.shortcut.hint')}>
      <Button size="sm" onClick={add}>{t('telegram.shortcut.add')}</Button>
    </SettingRow>
  );
}
