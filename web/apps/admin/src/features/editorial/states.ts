import type { EditorialPost } from './useEditorial';

type State = EditorialPost['state'];
type Presentation = {
  tone: 'ok' | 'warn' | 'bad' | 'off' | 'neutral' | 'lav';
  poll: 'processing' | 'moderation' | null;
  dim?: boolean;
};

// Если контракт расширится, TypeScript потребует определить поведение нового состояния.
export const states: Record<State, Presentation> = {
  queued: { tone: 'neutral', poll: 'processing' },
  preparing: { tone: 'neutral', poll: 'processing' },
  ready: { tone: 'lav', poll: 'processing' },
  testing: { tone: 'lav', poll: 'processing' },
  reviewing: { tone: 'warn', poll: 'processing' },
  waiting: { tone: 'warn', poll: 'moderation' },
  approved: { tone: 'ok', poll: 'moderation' },
  publish_ready: { tone: 'lav', poll: 'processing' },
  publishing: { tone: 'lav', poll: 'processing' },
  tested: { tone: 'lav', poll: null },
  published: { tone: 'ok', poll: null },
  failed: { tone: 'bad', poll: null },
  uncertain: { tone: 'warn', poll: null },
  rejected: { tone: 'bad', poll: null, dim: true },
  expired: { tone: 'off', poll: null, dim: true },
  superseded: { tone: 'off', poll: null, dim: true },
};

/** Точка состояния: живая, пока сервер что-то делает с выпуском. Неизвестное состояние — пустая точка. */
export function dotOf(state?: string | null): { tone: 'ok' | 'warn' | 'bad' | 'off' | 'accent'; live: boolean } {
  const s = state ? states[state as State] : undefined;
  if (!s) return { tone: 'off', live: false };
  return { tone: s.tone === 'neutral' || s.tone === 'lav' ? 'accent' : s.tone, live: s.poll === 'processing' };
}
