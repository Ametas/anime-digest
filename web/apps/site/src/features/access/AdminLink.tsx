import { useTranslation } from '@anime-hub/i18n';
import { ShieldIcon } from '@anime-hub/ui';
import { NavLink } from 'react-router';
import { useAccessStatus } from './useAccess';

/**
 * Пункт «Админка» в боковой панели: есть только у администратора чата модерации (остальным сервер отвечает 404, пункта нет). Ведёт на экран «Админка»
 * внутри оболочки сайта (`AdminHost`): без перехода на другую страницу. Код админки в бандл сайта не входит.
 */
export function AdminLink({ className }: { className?: string }) {
  const { t } = useTranslation('site');
  const status = useAccessStatus();
  if (!status.data) return null;
  const label = t('nav.admin');
  return (
    <NavLink to="/admin" className={className} data-label={label} aria-label={label}>
      <ShieldIcon />
    </NavLink>
  );
}
