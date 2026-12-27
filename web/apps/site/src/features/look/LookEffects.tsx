import { useAmbient } from '@anime-hub/ui';
import { useEffect } from 'react';
import { useEntitlements } from '../plan';
import { Festive, Garland, SeasonFx } from './lazy';
import { MascotLayer } from './MascotLayer';
import { prefersReducedMotion } from './hooks';
import { usePrefs } from './prefs';
import { useStageGuest } from './stage';
import { useLookState } from './useLookState';

/**
 * Применяет вид к странице: `data-look` (тема), `data-season` (оттенки сезона), `data-fest` (праздничное оформление ui) и `data-pro` у `<html>`,
 * рисует маскота на фоне, сезонные эффекты и гирлянду. Выбор администратора берётся из API, личный — с устройства. Смена темы идёт плавным переходом (0.6 с).
 */
export function LookEffects({ guest = false }: { /** Страница входа: сессии нет, тариф не запрашиваем. */ guest?: boolean }) {
  const state = useLookState({ guest });
  const prefs = usePrefs();
  const stage = useStageGuest();
  useAmbient();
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
      {prefs.mascotOn && !guest && <MascotLayer choice={stage ?? prefs.mascot} pose={prefs.pose} glow={prefs.fx && !state.fxForbidden} themeEyes={prefs.eyesTheme} />}
      <Festive>
        {state.fx && <SeasonFx season={state.season} light={state.look === 'light'} on />}
        {state.fest && <Garland />}
      </Festive>
    </>
  );
}

