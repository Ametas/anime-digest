import { useTranslation } from '@anime-hub/i18n';
import { Panel } from '@anime-hub/ui';
import type { RouteObject } from 'react-router';

/** Заглушка экрана до его переноса из демо (задача W3). Бизнес-логики нет. */
function StubPage({ name }: { name: string }) {
  const { t } = useTranslation('site');
  return (
    <main>
      <h1>{t(`nav.${name}`)}</h1>
      <Panel>{t('stub')}</Panel>
    </main>
  );
}

export const stubRoute = (name: string): RouteObject => ({ path: `/${name}`, element: <StubPage name={name} /> });
