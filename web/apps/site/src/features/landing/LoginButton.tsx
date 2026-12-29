import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { loginPage } from '../session';

/** Кнопка входа на гостевой главной: ведёт на страницу входа через Telegram. */
export function LoginButton({ variant = 'fill', size, children }: { variant?: 'fill' | 'outline'; size?: 'sm' | 'md'; children?: ReactNode }) {
  const { t } = useTranslation('site');
  return (
    <Button radial variant={variant} size={size} onClick={() => window.location.assign(loginPage())}>
      {children ?? t('landing.hero.login')}
    </Button>
  );
}
