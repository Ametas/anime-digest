import { useTranslation } from '@anime-hub/i18n';
import { Button, SettingGroup, SettingRow } from '@anime-hub/ui';
import { inTelegram } from '../telegram';
import { type Login, useLinkService, useLoginProviders, useLogins, useUnlink } from './hooks';
import type { LoginService, OauthProvider } from './model';

/**
 * Способы входа: что привязано и что можно привязать. Пока у сайта нет ключей Google и Discord, а у человека только
 * Telegram, выбирать не из чего и раздела нет. Внутри Telegram привязки нет: Google не открывает свою страницу во встроенном браузере.
 */
export function LoginsPanel() {
  const { t } = useTranslation('site');
  const logins = useLogins().data;
  const offered = useLoginProviders().data ?? [];
  if (!logins) return null;
  const linked = new Map(logins.map((l) => [l.provider, l]));
  const canLink = !inTelegram();
  const others = (['google', 'discord'] as const).filter((p) => linked.has(p) || (canLink && offered.includes(p)));
  if (others.length === 0) return null;
  return (
    <SettingGroup title={t('settings.logins.title')} note={canLink && t('settings.logins.merge')}>
      {(['telegram', ...others] as const).map((service) => <LoginRow key={service} service={service} login={linked.get(service)} canLink={canLink} />)}
    </SettingGroup>
  );
}

function LoginRow({ service, login, canLink }: { service: LoginService; login: Login | undefined; canLink: boolean }) {
  const { t } = useTranslation('site');
  const link = useLinkService();
  const unlink = useUnlink();
  const name = t(`login.service.${service}`);
  const state = login
    ? login.username ? t('settings.logins.linked', { name: login.username }) : t('settings.logins.linkedNoName')
    : t(service === 'telegram' ? 'settings.logins.telegramNone' : 'settings.logins.none');
  return (
    <SettingRow
      title={name}
      hint={<>{state}{(link.isError || unlink.isError) && <span role="alert"> {t('settings.logins.error')}</span>}</>}
    >
      {!login && canLink && (
        <Button variant="fill" size="sm" aria-label={`${t('settings.logins.link')} ${name}`} loading={link.isPending} onClick={() => link.mutate(service)}>
          {t('settings.logins.link')}
        </Button>
      )}
      {login?.removable && (
        <Button size="sm" aria-label={`${t('settings.logins.unlink')} ${name}`} loading={unlink.isPending} onClick={() => unlink.mutate(service as OauthProvider)}>
          {t('settings.logins.unlink')}
        </Button>
      )}
    </SettingRow>
  );
}

/** Коротко для списка разделов: чем можно войти. */
export function LoginsSummary() {
  const { t } = useTranslation('site');
  const logins = useLogins().data;
  return logins ? logins.map((l) => t(`login.service.${l.provider}`)).join(', ') : null;
}
