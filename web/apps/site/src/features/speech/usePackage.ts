import { useTranslation } from '@anime-hub/i18n';
import { useQuery } from '@tanstack/react-query';
import { useEffect, useRef, useState } from 'react';
import { activate, download, installed, removePackage, supportsLocal } from './modelStore';
import manifest from './package-manifest.json';
import { changes, invalidateModel, selectMode, useMode, useRevision, type Mode } from './preference';

/** Состояние пакета и действия над ним: установка, обновление, удаление. Одна операция за раз. */
export function usePackage() {
  const { t } = useTranslation('site');
  const current = useMode();
  const revision = useRevision();
  const [problem, setProblem] = useState('');
  const [operation, setOperation] = useState<'install' | 'remove'>();
  const [percent, setPercent] = useState(0);
  const pending = useRef<AbortController | null>(null);
  const supported = supportsLocal();
  const info = useQuery({
    queryKey: ['speech', 'installed', revision], retry: false, gcTime: 0, networkMode: 'always',
    queryFn: async () => (await installed()) ?? null,
    enabled: supported,
  });
  const ready = info.data === manifest.version;
  useEffect(() => {
    const cancel = () => pending.current?.abort();
    changes.addEventListener('change', cancel);
    return () => { changes.removeEventListener('change', cancel); cancel(); };
  }, []);

  function choose(value: Mode) {
    setProblem('');
    try { selectMode(value); }
    catch { setProblem(t('speech.local.storage')); }
  }

  async function manage(remove: boolean) {
    if (pending.current) return;
    setPercent(0);
    setProblem('');
    setOperation(remove ? 'remove' : 'install');
    try {
      // Сначала прерываем установку и распознавание в других вкладках, потом очищаем хранилище.
      if (remove) {
        if (current === 'warm') selectMode('device');
        invalidateModel();
      }
      const controller = new AbortController();
      pending.current = controller;
      const { signal } = controller;
      await navigator.locks.request('neksa-speech', { signal }, async () => {
        if (remove) return removePackage();
        if (!ready && await installed() === manifest.version) return;
        const files = await download(signal, setPercent);
        const { probe } = await import('./localEngine');
        await probe(files, signal);
        await activate(files, signal);
      });
      pending.current = null;
      invalidateModel();
    } catch (error) {
      if (!pending.current?.signal.aborted) {
        const storage = remove || (error instanceof DOMException && error.name === 'QuotaExceededError');
        setProblem(t(storage ? 'speech.local.storage' : 'speech.local.failed'));
      }
    } finally { pending.current = null; setOperation(undefined); }
  }

  return { current, supported, info, ready, operation, percent, problem, choose, manage, cancel: () => pending.current?.abort() };
}
