import { post } from './bridge';
import { inTelegram } from './launch';

const FEEL = {
  /** Лёгкий толчок: серия отмечена, жест сработал. */
  tap: { type: 'impact', impact_style: 'light' },
  /** Двойной: дело сделано, тайтл досмотрен. */
  done: { type: 'notification', notification_type: 'success' },
} as const;

/** Отклик телефона. Есть только в приложении Telegram, в браузере ничего не делает. */
export function haptic(kind: keyof typeof FEEL): void {
  if (inTelegram()) post('web_app_trigger_haptic_feedback', FEEL[kind]);
}
