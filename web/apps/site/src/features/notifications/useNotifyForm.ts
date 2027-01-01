import { ApiError, type components } from '@anime-hub/api/site';
import { useEffect, useRef, useState } from 'react';
import { usePutSettings } from './hooks';

export type NotifyValues = components['schemas']['PutSettings'];

/** С каким промежутком включаются тихие часы в первый раз: границы сразу видны и меняются рядом. */
const NIGHT = { quiet_from: '23:00', quiet_to: '08:00' } as const;

/**
 * Настройки уведомлений, которые сохраняются сами. API принимает их только целиком, поэтому правки копятся поверх серверных значений: вторая
 * правка уходит вместе с первой, даже если та ещё в пути. Не сохранилось — показываем то, что на сервере, и говорим об этом.
 */
export function useNotifyForm(saved: NotifyValues) {
  const put = usePutSettings();
  const [edits, setEdits] = useState<Partial<NotifyValues>>({});
  const latest = useRef<Partial<NotifyValues>>({});
  const values: NotifyValues = { digest_time: saved.digest_time, notifications_enabled: saved.notifications_enabled, quiet_from: saved.quiet_from ?? null, quiet_to: saved.quiet_to ?? null, ...edits };
  const night = useRef<{ quiet_from: string; quiet_to: string }>(NIGHT);
  useEffect(() => {
    if (values.quiet_from && values.quiet_to) night.current = { quiet_from: values.quiet_from, quiet_to: values.quiet_to };
  }, [values.quiet_from, values.quiet_to]);

  const change = (patch: Partial<NotifyValues>) => {
    const next = { ...latest.current, ...patch };
    latest.current = next;
    setEdits(next);
    put.mutate({ ...values, ...next }, {
      // пришёл ответ на последнюю правку: дальше верим серверу
      onSettled: () => { if (latest.current === next) { latest.current = {}; setEdits({}); } },
    });
  };
  return {
    values,
    change,
    setQuiet: (on: boolean) => change(on ? night.current : { quiet_from: null, quiet_to: null }),
    error: put.error && (put.error instanceof ApiError && put.error.status === 400 ? 'badTime' as const : 'save' as const),
  };
}
