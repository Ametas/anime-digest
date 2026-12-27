import { useTranslation } from '@anime-hub/i18n';
import { Button, Panel, SettingRow } from '@anime-hub/ui';
import { Link } from 'react-router';

/** Вход в проверку из раздела «Модели»: сама проверка — сотня картинок, поэтому живёт на своей странице. */
export function FramesLink() {
  const { t } = useTranslation('admin');
  return (
    <Panel title={t('frames.title')}>
      <SettingRow title={t('frames.link.title')} hint={t('frames.link.hint')}>
        <Button asChild variant="ghost"><Link to="/models/frames">{t('frames.link.open')}</Link></Button>
      </SettingRow>
    </Panel>
  );
}
