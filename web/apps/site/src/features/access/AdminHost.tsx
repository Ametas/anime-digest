import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState } from '@anime-hub/ui';
import { useEffect, useRef, useState } from 'react';
import { Link, Navigate } from 'react-router';
import { ADMIN_PAGE, useAccessStatus, useElevateAdmin } from './useAccess';

/** Модуль встраиваемой админки: отдаётся шлюзом `admin_gate` вместе со всей админкой (без админской сессии — пустой 404), в бандл сайта не входит. */
const ADMIN_EMBED = '/admin/embed.js';

interface Embedded {
  mountAdmin: (container: HTMLElement) => Promise<{ unmount: () => void }>;
}

type Phase = 'opening' | 'ready' | 'failed';

/**
 * Экран «Админка» внутри оболочки сайта (без перехода на другую страницу): администратору открывается админская сессия (подтверждением входа на сайт,
 * как кнопкой в настройках), затем с сервера подгружается код админки и монтируется сюда. Не администратору (сервер отвечает 404) — возврат на главную.
 * Не удалось подгрузить (старый кеш, сеть) — предлагаем открыть админку отдельной страницей. Права, как и раньше, проверяет только сервер.
 */
export function AdminHost() {
  const { t } = useTranslation('site');
  const status = useAccessStatus();
  const elevate = useElevateAdmin();
  const target = useRef<HTMLDivElement>(null);
  const [phase, setPhase] = useState<Phase>('opening');
  const data = status.data;

  useEffect(() => {
    if (!data || !target.current) return;
    let cancelled = false;
    let unmount: (() => void) | undefined;
    (async () => {
      await elevate.mutateAsync({ status: data, method: 'confirm' });
      const mod = (await import(/* @vite-ignore */ ADMIN_EMBED)) as Embedded;
      if (cancelled || !target.current) return;
      const app = await mod.mountAdmin(target.current);
      if (cancelled) app.unmount();
      else { unmount = app.unmount; setPhase('ready'); }
    })().catch(() => { if (!cancelled) setPhase('failed'); });
    return () => { cancelled = true; unmount?.(); };
    // `elevate` пересоздаётся на каждый рендер: запуск зависит только от того, что известно о доступе
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [data?.elevated, Boolean(data)]);

  if (status.isSuccess && !data) return <Navigate to="/" replace />;
  return (
    <main>
      {phase === 'failed' && (
        <EmptyState title={t('settings.admin.error.failed')} action={<Button variant="fill" onClick={() => window.location.assign(ADMIN_PAGE)}>{t('settings.admin.button.open')}</Button>}>
          <p><Link to="/settings">{t('nav.settings')}</Link></p>
        </EmptyState>
      )}
      <div ref={target} hidden={phase !== 'ready'} />
    </main>
  );
}
