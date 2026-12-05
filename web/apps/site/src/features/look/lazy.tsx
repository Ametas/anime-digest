import { Component, lazy, type ReactNode, Suspense } from 'react';

/**
 * Праздничное оформление и сезонные эффекты лежат в отдельном куске (`@anime-hub/ui/festive`) и грузятся, только когда понадобились:
 * знак с короной или колпаком, гирлянда, частицы, конфетти. Пользователю без праздника и без эффектов этот код не приходит вообще.
 */
const festive = () => import('@anime-hub/ui/festive');

export const Garland = lazy(() => festive().then((m) => ({ default: m.Garland })));
export const SeasonFx = lazy(() => festive().then((m) => ({ default: m.SeasonFx })));
export const LogoDeco = lazy(() => festive().then((m) => ({ default: m.LogoDeco })));
export const FestStrip = lazy(() => import('./FestStrip').then((m) => ({ default: m.FestStrip })));

/** Конфетти: кусок подгружается при первом вызове. Не загрузился — конфетти пропускается. */
export async function fireConfetti(): Promise<void> {
  try {
    (await festive()).fireConfetti();
  } catch {
    // декор: сбой сети не должен ломать переключатель
  }
}

class Quiet extends Component<{ children: ReactNode }, { failed: boolean }> {
  override state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  override render() {
    return this.state.failed ? null : this.props.children;
  }
}

/** Оболочка для ленивого декора: пока кусок грузится, и если он не загрузился, не показывает ничего, остальной экран не страдает. */
export function Festive({ children }: { children: ReactNode }) {
  return (
    <Quiet>
      <Suspense fallback={null}>{children}</Suspense>
    </Quiet>
  );
}
