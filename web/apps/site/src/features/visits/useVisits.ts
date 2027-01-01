import { createSiteClient } from '@anime-hub/api/site';
import { useEffect, useState } from 'react';
import { inTelegram } from '../telegram';
import { takeArrival, takeCounted } from './arrival';
import { notice } from './notice';
import { createTracker, REPORT_MS, type VisitEvent } from './tracker';

/** Отправка не мешает странице: ответа не ждём, сбой ничего не меняет. `keepalive` доставляет отчёт и при закрытии вкладки. */
function send(events: VisitEvent[]) {
  if (notice() === 'off') return;
  createSiteClient().POST('/v1/public/visit', { body: { events, ...(inTelegram() ? { app: true } : {}), ...takeArrival() }, keepalive: true }).catch(() => {});
}

const TOUCHES = ['pointerdown', 'pointermove', 'keydown', 'scroll', 'wheel'] as const;

/** Учёт посещений: какие страницы открывают и сколько на них проводят. Один на приложение, вызывается в каркасе. */
export function useVisits(path: string): void {
  const [visits] = useState(() => {
    const tracker = createTracker(send);
    if (takeCounted()) tracker.resume(path);
    return tracker;
  });

  useEffect(() => visits.open(path), [visits, path]);

  useEffect(() => {
    const visibility = () => (document.hidden ? visits.hide() : visits.show());
    const touch = () => visits.touch();
    const timer = window.setInterval(() => visits.report(), REPORT_MS);
    document.addEventListener('visibilitychange', visibility);
    window.addEventListener('pagehide', visits.hide);
    TOUCHES.forEach((name) => window.addEventListener(name, touch, { passive: true, capture: true }));
    return () => {
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', visibility);
      window.removeEventListener('pagehide', visits.hide);
      TOUCHES.forEach((name) => window.removeEventListener(name, touch, { capture: true }));
    };
  }, [visits]);
}
