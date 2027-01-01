import { useTranslation } from '@anime-hub/i18n';
import { Button, Progress, Select, SettingRow, Switch } from '@anime-hub/ui';
import { useQuery } from '@tanstack/react-query';
import { useEffect, useRef, useState } from 'react';
import { activate, download, fileSize, installed, removePackage, supportsLocal } from './modelStore';
import manifest from './package-manifest.json';
import { changes, invalidateModel, selectMode, useMode, useRevision, type Mode } from './preference';
import { useDeviceAllowed } from './useDeviceAllowed';
import styles from './Speech.module.css';

export function SpeechSettings() {
  const { t, i18n } = useTranslation('site');
  const current = useMode();
  const revision = useRevision();
  const [problem, setProblem] = useState('');
  const [operation, setOperation] = useState<'install' | 'remove'>();
  const [percent, setPercent] = useState(0);
  const pending = useRef<AbortController | null>(null);
  const supported = supportsLocal();
  const allowed = useDeviceAllowed();
  const local = current !== 'server';
  const info = useQuery({
    queryKey: ['speech', 'installed', revision], retry: false, gcTime: 0, networkMode: 'always',
    queryFn: async () => (await installed()) ?? null,
    enabled: supported,
  });
  const ready = info.data === manifest.version;
  const busy = Boolean(operation);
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

  const size = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 }).format(fileSize / 1048576);
  // Выключено в админке: строка нужна только тем, кому есть что вернуть или удалить.
  if (!allowed && !local && !info.data) return null;
  const hint = !allowed ? 'disabled' : local ? 'hint' : 'default';
  const action = ready ? 'reinstall' : info.data ? 'update' : 'install';
  return (
    <>
      <SettingRow title={t('speech.local.title')} hint={t('speech.local.' + hint)}>
        <Select label={t('speech.local.title')} hideLabel disabled={busy} value={local ? 'device' : 'server'}
          onValueChange={(v) => choose(v === 'device' ? 'device' : 'server')}
          options={[{ value: 'server', label: t('speech.local.server') }, ...(allowed || local ? [{ value: 'device', label: t('speech.local.device') }] : [])]} />
      </SettingRow>
      {allowed && local && !supported && <p role="status" className={styles.hint}>{t('speech.local.unsupported')}</p>}
      {supported && (local || info.data) && (
        <div className={styles.form}>
          <div className={styles.hint} role="status">
            {t('speech.local.package', { size, version: manifest.version })}{' '}
            {t(info.isPending ? 'speech.local.checking' : ready ? 'speech.local.installed' : allowed ? 'speech.local.missing' : 'speech.local.absent')}
          </div>
          {operation === 'install' && <Progress value={percent} aria-label={t('speech.local.install')} />}
          <div className={styles.actions}>
            {operation === 'install'
              ? <Button size="sm" onClick={() => pending.current?.abort()}>{t('speech.cancel')}</Button>
              : allowed && local && <Button size="sm" variant={ready ? 'outline' : 'fill'} disabled={busy || info.isPending || info.isError}
                  onClick={() => void manage(false)}>{t('speech.local.' + action)}</Button>}
            {info.data && <Button size="sm" variant="danger" disabled={busy} onClick={() => void manage(true)}>{t('speech.local.remove')}</Button>}
          </div>
          {allowed && local && ready && <SettingRow title={t('speech.local.warm')} hint={t('speech.local.warmHint')}>
            <Switch aria-label={t('speech.local.warm')} checked={current === 'warm'} disabled={busy}
              onCheckedChange={(on) => choose(on ? 'warm' : 'device')} />
          </SettingRow>}
        </div>
      )}
      {(problem || info.isError) && <p className={styles.hint} role="alert">{problem || t('speech.local.storage')}</p>}
    </>
  );
}
