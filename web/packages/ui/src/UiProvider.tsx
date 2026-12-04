import type { ReactNode } from 'react';
import { Toaster } from './primitives/Toaster';
import { TooltipProvider } from './primitives/Tooltip';

/** Один провайдер на приложение: подсказки и уведомления. Подключается в корне, а не в каждом экране. */
export function UiProvider({ children }: { children: ReactNode }) {
  return (
    <TooltipProvider delayDuration={300}>
      {children}
      <Toaster />
    </TooltipProvider>
  );
}
