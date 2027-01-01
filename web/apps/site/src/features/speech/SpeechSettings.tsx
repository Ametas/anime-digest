import { useTranslation } from '@anime-hub/i18n';
import { Button, Progress, Select, SettingRow, Switch } from '@anime-hub/ui';
import { fileSize } from './modelStore';
import manifest from './package-manifest.json';
import { useDeviceAllowed } from './useDeviceAllowed';
import { usePackage } from './usePackage';
import styles from './Speech.module.css';

export function SpeechSettings() {
  const { t, i18n } = useTranslation('site');
  const allowed = useDeviceAllowed();
  const { current, supported, info, ready, operation, percent, problem, choose, manage, cancel } = usePackage();
  const local = current !== 'server';
  const busy = Boolean(operation);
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
              ? <Button size="sm" onClick={cancel}>{t('speech.cancel')}</Button>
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
