import { useEffect } from 'react';
import { useEntitlements } from '../plan';
import { Garland } from './Garland';
import { prefersReducedMotion } from './hooks';
import { usePrefs } from './prefs';
import { SeasonFx } from './SeasonFx';
import { useLookState } from './useLookState';

/**
 * Применяет вид к странице: `data-look` (тема), `data-season` (оттенки сезона), `data-fest` (праздничное оформление ui) и `data-pro` у `<html>`,
 * рисует сезонные эффекты и гирлянду. Выбор администратора берётся из API, личный — с устройства. Смена темы идёт плавным переходом (0.6 с).
 */
export function LookEffects({ guest = false }: { /** Страница входа: сессии нет, тариф не запрашиваем. */ guest?: boolean }) {
  const state = useLookState();
  const prefs = usePrefs();
  const pro = (useEntitlements({ enabled: !guest }).data?.plan?.code ?? 'free') !== 'free';
  useEffect(() => {
    const root = document.documentElement;
    root.dataset.look = state.look;
    root.dataset.season = state.season;
    root.dataset.fest = state.fest ? '1' : '0';
    root.dataset.pro = pro ? '1' : '0';
  }, [state.look, state.season, state.fest, pro]);
  useEffect(() => {
    if (prefersReducedMotion()) return;
    const root = document.documentElement;
    root.classList.add('theming');
    const timer = window.setTimeout(() => root.classList.remove('theming'), 600);
    return () => window.clearTimeout(timer);
  }, [prefs.look, state.season]);
  return (
    <>
      <SeasonFx season={state.season} light={state.look === 'light'} on={state.fx} />
      {state.fest && <Garland />}
    </>
  );
}

