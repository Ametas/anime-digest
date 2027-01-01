import { useTranslation } from '@anime-hub/i18n';
import type { components } from '@anime-hub/api/site';
import { Button } from '@anime-hub/ui';
import { useMerge, useMergePreview } from './hooks';
import { AFTER_LINK, loginErrorOf } from './useLogin';
import styles from './LoginForm.module.css';

type Side = components['schemas']['MergeSide'];

const back = () => window.location.replace(AFTER_LINK);

/** Второй аккаунт нашёлся при привязке: показываем, что с чем сольётся, и ждём подтверждения, потому что отменить слияние нельзя. */
export function MergeOffer() {
  const { t } = useTranslation('site');
  const preview = useMergePreview();
  const merge = useMerge(back);
  if (preview.isPending) return <p role="status">{t('login.checking')}</p>;
  const error = merge.error ?? preview.error;
  return (
    <div className={styles.form}>
      {preview.data && !error && (
        <>
          <h2 className={styles.question}>{t('login.merge.title')}</h2>
          <p className={styles.note}>{t('login.merge.hint')}</p>
          <dl className={styles.sides}>
            <SideRow label={t('login.merge.keep')} side={preview.data.keep} />
            <SideRow label={t('login.merge.join')} side={preview.data.join} />
          </dl>
          {preview.data.shared > 0 && <p className={styles.note}>{t('login.merge.shared', { count: preview.data.shared })}</p>}
          <p className={styles.note}>{t('login.merge.final')}</p>
          <Button variant="fill" loading={merge.isPending} onClick={() => merge.mutate()}>{t('login.merge.confirm')}</Button>
          <Button variant="outline" disabled={merge.isPending} onClick={back}>{t('login.merge.cancel')}</Button>
        </>
      )}
      {error && (
        <>
          <p role="alert" className={styles.error}>{t(`login.error.${loginErrorOf(error)}`)}</p>
          <Button variant="fill" onClick={back}>{t('login.back')}</Button>
        </>
      )}
    </div>
  );
}

function SideRow({ label, side }: { label: string; side: Side }) {
  const { t } = useTranslation('site');
  const services = side.logins.map((l) => t(`login.service.${l}`, { defaultValue: l })).join(', ');
  return (
    <div>
      <dt>{label}</dt>
      <dd>{side.name ? t('login.merge.side', { name: side.name, services }) : services}</dd>
      <dd>{t('login.merge.entries', { count: side.entries })}</dd>
    </div>
  );
}
