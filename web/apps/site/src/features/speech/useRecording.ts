import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { useSheetClosing } from '@anime-hub/ui';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { capture } from './capture';
import { speechError } from './recognizer';
import type { SpeechSetup } from './SpeechSource';

export type Stage = 'ready' | 'permission' | 'recording' | 'processing';

/**
 * Один цикл записи: разрешение, запись, распознавание. Отмена, закрытие шторки, уход в фон и размонтирование обрывают его, и `done` после них не
 * вызывается. Звук и текст здесь не хранятся.
 */
export function useRecording({ status, recognizer, local }: SpeechSetup, done: (text: string) => void, silent?: () => void) {
  const { t } = useTranslation('site');
  const [stage, setStage] = useState<Stage>('ready');
  const [error, setError] = useState('');
  const [denied, setDenied] = useState(false);
  const [elapsed, setElapsed] = useState(0);
  const [level, setLevel] = useState(0);
  const active = useRef<AbortController | null>(null);
  const stop = useRef<() => void>(undefined);
  const closing = useSheetClosing();

  useLayoutEffect(() => {
    if (closing) active.current?.abort();
    return () => active.current?.abort();
  }, [closing]);

  function cancel() {
    active.current?.abort();
    active.current = null;
    stop.current = undefined;
    setStage('ready');
    setError('');
  }

  useEffect(() => {
    const hidden = () => { if (document.hidden && active.current) cancel(); };
    document.addEventListener('visibilitychange', hidden);
    window.addEventListener('pagehide', cancel);
    return () => {
      document.removeEventListener('visibilitychange', hidden);
      window.removeEventListener('pagehide', cancel);
    };
  }, []);

  async function start(lang: string) {
    if (active.current) return;
    const controller = new AbortController();
    const { signal } = controller;
    active.current = controller;
    setStage('permission');
    setError('');
    setDenied(false);
    setElapsed(0);
    setLevel(0);
    let timer: number | undefined;
    signal.addEventListener('abort', () => window.clearInterval(timer), { once: true });
    try {
      const pcm = await capture({
        signal, seconds: status.max_seconds, rate: status.sample_rate_hz,
        onStart: (finish) => {
          stop.current = finish;
          setStage('recording');
          const startTime = performance.now();
          timer = window.setInterval(() => setElapsed(Math.floor((performance.now() - startTime) / 1000)), 250);
        },
        onLevel: (next) => { if (!signal.aborted) setLevel(next); },
        onStop: () => { window.clearInterval(timer); stop.current = undefined; setStage('processing'); },
      });
      const result = await recognizer.transcribe(pcm, lang, signal);
      if (signal.aborted) return;
      setStage('ready');
      if (result) { done(result); return; }
      setError(t('speech.errors.empty'));
      silent?.();
    } catch (e) {
      if (signal.aborted) return;
      const reason = speechError(e);
      setDenied(reason === 'denied');
      if (e instanceof ApiError && e.status === 429 && e.retryAfterSecs) {
        setError(t('speech.errors.wait', { seconds: e.retryAfterSecs }));
      } else {
        setError(t(local && reason === 'unavailable' ? 'speech.local.recover' : `speech.errors.${reason}`));
      }
      setStage('ready');
    } finally {
      window.clearInterval(timer);
      if (active.current === controller) { active.current = null; stop.current = undefined; }
    }
  }
  return { stage, error, denied, elapsed, level, cancel, start, finish: () => stop.current?.() };
}
