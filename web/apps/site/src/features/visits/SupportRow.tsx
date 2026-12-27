import { useTranslation } from '@anime-hub/i18n';
import { Button, ExternalLink, SettingRow } from '@anime-hub/ui';
import { useChoice } from './useChoice';

/** «Связаться с нами» на страницах документов. Поддержка не настроена — строки нет. */
export function SupportRow({ hint }: { hint: string }) {
  const { t } = useTranslation('site');
  const url = useChoice().data?.support_url;
  if (!url) return null;
  return (
    <SettingRow title={t('visits.privacy.support')} hint={hint}>
      <Button asChild size="sm"><ExternalLink href={url}>{t('visits.privacy.supportOpen')}</ExternalLink></Button>
    </SettingRow>
  );
}
