import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { Link, useLocation } from 'react-router';
import { twinAddress } from './address';
import { CHOSEN } from './choice';

/** Ссылка гостя на эту же страницу на другом языке. Открывается с загрузкой: адрес и тексты у языков разные. Выбор запоминается. */
export function LanguageLink({ className }: { className?: string }) {
  const { t } = useTranslation('site');
  const { pathname, search } = useLocation();
  const { language, href } = twinAddress(pathname, search);
  return (
    <Button asChild variant="ghost" size="icon" className={className}>
      <Link reloadDocument to={href + CHOSEN} hrefLang={language} lang={language} aria-label={t(`settings.language.${language}`)}>{language.toUpperCase()}</Link>
    </Button>
  );
}
