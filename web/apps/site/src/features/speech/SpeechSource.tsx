import { lazy, type ReactNode, Suspense } from 'react';
import { supportsCapture } from './capture';
import { useMode } from './preference';
import { serverRecognizer, type SpeechRecognizer, type SpeechStatus, useSpeechStatus } from './recognizer';
import { useDeviceAllowed } from './useDeviceAllowed';

const DeviceSource = lazy(async () => ({ default: (await import('./DeviceSource')).DeviceSource }));

/** Чем распознаём: сервер или устройство. `local` определяет, уйдёт ли фраза куда-то сама. */
export interface SpeechSetup { status: SpeechStatus; recognizer: SpeechRecognizer; local: boolean }

export interface SourceProps {
  /** Пока модель на устройстве готовится или не запустилась. */
  fallback: (state: 'preparing' | 'broken') => ReactNode;
  children: (setup: SpeechSetup) => ReactNode;
}

/** Режим записи, который выбрал человек, если им сейчас можно пользоваться; иначе `null`. */
export function useSpeechMode(): { status: SpeechStatus } | 'device' | null {
  const local = useMode() !== 'server';
  const allowed = useDeviceAllowed();
  const status = useSpeechStatus(!local).data;
  // Режим выключили в админке: человек выбрал не отправлять звук, поэтому на сервер сами не переключаем.
  if (!supportsCapture()) return null;
  if (local) return allowed ? 'device' : null;
  return status ? { status } : null;
}

/** Готовит выбранный режим и отдаёт распознаватель содержимому. */
export function SpeechSource({ mode, fallback, children }: SourceProps & { mode: NonNullable<ReturnType<typeof useSpeechMode>> }) {
  if (mode !== 'device') return children({ status: mode.status, recognizer: serverRecognizer, local: false });
  return <Suspense fallback={fallback('preparing')}><DeviceSource fallback={fallback}>{children}</DeviceSource></Suspense>;
}
