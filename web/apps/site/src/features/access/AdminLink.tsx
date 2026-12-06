import { useTranslation } from '@anime-hub/i18n';
import { ShieldIcon } from '@anime-hub/ui';
import { useEffect } from 'react';
import { Link, useNavigate } from 'react-router';
import { ADMIN_PAGE, useAccessStatus, useOpenAdmin } from './useAccess';

/**
 * Пункт «Админка» в боковой панели: есть только у администратора чата модерации (остальным сервер отвечает 404, пункта нет), а `/admin/` без админской
 * сессии всё равно отвечает пустым 404. Админская сессия уже открыта — обычный переход. Не открыта — один клик подтверждает её тем же вызовом, что и кнопка
 * в настройках (способ «подтверждением входа на сайт»), и ведёт в админку; не вышло — отправляем в настройки, где причина объяснена и есть passkey.
 * Код админки в бандл сайта не входит.
 */
export function AdminLink({ className }: { className?: string }) {
  const { t } = useTranslation('site');
  const navigate = useNavigate();
  const status = useAccessStatus();
  const { open, failure } = useOpenAdmin();
  useEffect(() => {
    if (failure) void navigate('/settings');
  }, [failure, navigate]);
  const data = status.data;
  if (!data) return null;
  const label = t('nav.admin');
  return (
    <Link
      reloadDocument
      to={ADMIN_PAGE}
      className={className}
      data-label={label}
      aria-label={label}
      onClick={(e) => {
        if (data.elevated) return;
        e.preventDefault();
        open(data, 'confirm');
      }}
    >
      <ShieldIcon />
    </Link>
  );
}
