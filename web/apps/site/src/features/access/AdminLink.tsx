import { useTranslation } from '@anime-hub/i18n';
import { ShieldIcon } from '@anime-hub/ui';
import { NavLink } from 'react-router';
import { useAccessStatus } from './useAccess';

/**
 * Пункт «Админка» в боковой панели: есть только у администратора чата модерации (остальным сервер отвечает 404, пункта нет). Ведёт на экран «Админка»
 * внутри оболочки сайта (`AdminHost`): без перехода на другую страницу. Код админки в бандл сайта не входит.
 */
export function AdminLink({ className, labeled = false }: { className?: string; /** С подписью рядом с иконкой (строка меню «Ещё»), а не только `aria-label`. */ labeled?: boolean }) {
  const { t } = useTranslation('site');
  const status = useAccessStatus();
  if (!status.data) return null;
  const label = t('nav.admin');
  return (
    <NavLink to="/admin" className={className} data-label={label} aria-label={labeled ? undefined : label}>
      <ShieldIcon />
      {labeled && <span>{label}</span>}
    </NavLink>
  );
}
