import type { ReactNode } from 'react';
import { usePointerEffects } from './hooks/usePointerEffects';
import { Toaster } from './primitives/Toaster';
import { TooltipProvider } from './primitives/Tooltip';

/** Один провайдер на приложение: подсказки, уведомления и общие эффекты указателя (радиальная заливка, наклон обложки). Подключается в корне, а не в каждом экране. */
export function UiProvider({ children, toastsLabel }: { children: ReactNode; /** Подпись области уведомлений для скринридера. */ toastsLabel?: string }) {
  usePointerEffects();
  return (
    <TooltipProvider delayDuration={300}>
      {children}
      <Toaster label={toastsLabel} />
    </TooltipProvider>
  );
}
