import { useCallback, useEffect, useState } from 'react';
import { listen, post } from './bridge';
import { inTelegram } from './launch';

/**
 * Ярлык миниаппа на главном экране телефона. `offered` — есть что предложить: Telegram его поддерживает, и ярлыка ещё нет (не все системы умеют
 * это проверить, тогда Telegram отвечает `unknown`).
 */
export function useHomeShortcut(): { offered: boolean; add: () => void } {
  const [offered, setOffered] = useState(false);
  useEffect(() => {
    if (!inTelegram()) return;
    const stop = [
      listen('home_screen_checked', (data) => setOffered(['missed', 'unknown'].includes((data as { status?: string } | null)?.status ?? ''))),
      listen('home_screen_added', () => setOffered(false)),
      listen('home_screen_failed', () => setOffered(false)),
    ];
    post('web_app_check_home_screen');
    return () => stop.forEach((off) => off());
  }, []);
  const add = useCallback(() => post('web_app_add_to_home_screen'), []);
  return { offered, add };
}
