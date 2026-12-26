import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, ExternalLink, Field, Segmented, Sheet } from '@anime-hub/ui';
import { type FormEvent, useEffect, useState } from 'react';
import { forgetInvite, pendingInvite } from '../telegram';
import { useAcceptInvite, useCreateInvite, useInvites, useInviteTargets, usePreviewInvite, useRevokeInvite } from './hooks';
import { inviteCode, inviteLink } from './model';
import styles from './Friends.module.css';

/** Отказ API понятным словом: `429` — лимит (друзей или попыток), `404` — код не подходит (по любой причине), остальное — общая ошибка. */
function failureKey(error: unknown, scope: 'create' | 'accept'): string {
  if (error instanceof ApiError && error.status === 429) return scope === 'create' ? 'friends.invite.createLimit' : 'friends.invite.accept.limit';
  if (error instanceof ApiError && error.status === 404) return 'friends.invite.accept.notFound';
  return 'friends.invite.error';
}

/** Создать приглашение: код виден один раз, поэтому ссылка показывается сразу и копируется кнопкой. */
function CreateInvite() {
  const { t } = useTranslation('site');
  const create = useCreateInvite();
  const targets = useInviteTargets().data ?? {};
  const [copied, setCopied] = useState(false);
  const link = create.data ? inviteLink(targets, create.data.code) : null;
  const copy = async () => {
    if (!link) return;
    try { await navigator.clipboard.writeText(link); setCopied(true); } catch { setCopied(false); }
  };
  return (
    <div className={styles.block}>
      <p className={styles.hint}>{t('friends.invite.createHint')}</p>
      <Button variant="fill" loading={create.isPending} onClick={() => { setCopied(false); create.mutate(); }}>{t('friends.invite.create')}</Button>
      {link && (
        <div className={styles.link} role="status">
          <Field label={t('friends.invite.linkLabel')} readOnly value={link} onFocus={(e) => e.currentTarget.select()} />
          <div className={styles.row}>
            <Button size="sm" onClick={() => void copy()}>{copied ? t('friends.invite.copied') : t('friends.invite.copy')}</Button>
            {(targets.app || targets.bot) && <Button asChild size="sm"><ExternalLink href={link}>{t('friends.invite.open')}</ExternalLink></Button>}
          </div>
          <p className={styles.hint}>{t('friends.invite.once', { days: 7 })}</p>
        </div>
      )}
      {create.isError && <p role="alert" className={styles.error}>{t(failureKey(create.error, 'create'))}</p>}
    </div>
  );
}

/** Принять приглашение по коду: сначала видно, кто приглашает, и только потом осознанное «Добавить». Код из ссылки в миниапп проверяется сам. */
function AcceptInvite() {
  const { t } = useTranslation('site');
  const [text, setText] = useState(() => pendingInvite() ?? '');
  const preview = usePreviewInvite();
  const accept = useAcceptInvite();
  const code = inviteCode(text);
  const check = (e: FormEvent) => { e.preventDefault(); accept.reset(); if (code) preview.mutate(code); };
  const reset = () => { preview.reset(); accept.reset(); setText(''); };
  const { mutate: look } = preview;
  useEffect(() => {
    const invited = pendingInvite();
    if (!invited) return;
    forgetInvite();
    look(invited);
  }, [look]);
  return (
    <form className={styles.block} onSubmit={check}>
      <Field label={t('friends.invite.accept.label')} placeholder={t('friends.invite.accept.placeholder')} value={text} maxLength={200}
        onChange={(e) => { setText(e.target.value); preview.reset(); accept.reset(); }}
        error={preview.isError ? t(failureKey(preview.error, 'accept')) : undefined} />
      {!preview.data && <Button type="submit" size="sm" loading={preview.isPending} disabled={!code}>{t('friends.invite.accept.check')}</Button>}
      {preview.data && !accept.data && (
        <div className={styles.link} role="status">
          <p>{t('friends.invite.accept.from', { name: preview.data.inviter_name })}</p>
          <div className={styles.row}>
            <Button variant="fill" size="sm" loading={accept.isPending} onClick={() => accept.mutate(code)}>{t('friends.invite.accept.confirm')}</Button>
            <Button size="sm" onClick={reset}>{t('friends.invite.accept.cancel')}</Button>
          </div>
        </div>
      )}
      {accept.data && <p role="status">{t(accept.data.created ? 'friends.invite.accept.done' : 'friends.invite.accept.already')}</p>}
      {accept.isError && <p role="alert" className={styles.error}>{t(failureKey(accept.error, 'accept'))}</p>}
    </form>
  );
}

/** Мои приглашения: сколько осталось использований и до какого числа; активное можно отозвать. */
function InviteList() {
  const { t, i18n } = useTranslation('site');
  const invites = useInvites();
  const revoke = useRevokeInvite();
  const active = (invites.data ?? []).filter((i) => i.active);
  if (active.length === 0) return null;
  const date = new Intl.DateTimeFormat(i18n.language, { day: 'numeric', month: 'long' });
  return (
    <ul className={styles.plain} aria-label={t('friends.invite.listLabel')}>
      {active.map((i) => (
        <li key={i.id}>
          <span>{t('friends.invite.until', { date: date.format(new Date(i.expires_at)), left: i.max_uses - i.uses })}</span>
          <Button size="sm" variant="linkDanger" loading={revoke.isPending && revoke.variables === i.id} onClick={() => revoke.mutate(i.id)}>{t('friends.invite.revoke')}</Button>
        </li>
      ))}
    </ul>
  );
}

export type InviteTab = 'link' | 'code';

/** Шторка «Новый друг»: своя ссылка или чужой код. Друзей добавляют только по приглашению (бот и сайт — одно правило). */
export function InviteSheet({ open, onOpenChange, tab, onTab }: { open: boolean; onOpenChange: (open: boolean) => void; tab: InviteTab; onTab: (tab: InviteTab) => void }) {
  const { t } = useTranslation('site');
  return (
    <Sheet size="narrow" open={open} onOpenChange={onOpenChange} title={t('friends.invite.title')} closeLabel={t('friends.close')}>
      <div className={styles.sheet}>
        <Segmented<InviteTab> block aria-label={t('friends.invite.title')} value={tab} onValueChange={onTab}
          options={[{ value: 'link', label: t('friends.invite.tabLink') }, { value: 'code', label: t('friends.invite.tabCode') }]} />
        {tab === 'link' ? <><CreateInvite /><InviteList /></> : <AcceptInvite />}
      </div>
    </Sheet>
  );
}
