import { type components, createSiteClient } from '@anime-hub/api/site';
import { pickLanguage } from '@anime-hub/i18n';
import { rememberLoginState, telegramAuthUrl } from '@anime-hub/shell';
import { loginPage } from '../session';

/** Сервис входа, который подтверждает человека сам (кроме Telegram: у него свой протокол). */
export type OauthProvider = components['schemas']['Provider'];
export type LoginService = 'telegram' | OauthProvider;

const INTENT_KEY = 'ah:login-intent';

/** Что человек начал, уходя к сервису: вход или привязку к аккаунту, и на каком языке была страница. */
export interface Intent {
  link: boolean;
  lang: string;
}

/** Недоступное хранилище не мешает: возврат считается обычным входом, а привязку всё равно решает API. */
function rememberIntent(link: boolean): void {
  try {
    window.sessionStorage.setItem(INTENT_KEY, JSON.stringify({ link, lang: document.documentElement.lang } satisfies Intent));
  } catch {
    /* хранилище закрыто */
  }
}

export function readIntent(): Intent {
  try {
    const saved = JSON.parse(window.sessionStorage.getItem(INTENT_KEY) ?? '{}') as Partial<Intent>;
    return { link: saved.link === true, lang: typeof saved.lang === 'string' ? saved.lang : '' };
  } catch {
    return { link: false, lang: '' };
  }
}

/**
 * Уходит к выбранному сервису в этой же вкладке. Человек подтверждает там, что это он, и возвращается на страницу входа (`useLogin`).
 * `link` — привязать сервис к аккаунту, в который уже вошли.
 */
export async function goToService(service: LoginService, { link = false } = {}): Promise<void> {
  const client = createSiteClient();
  let url: string;
  if (service === 'telegram') {
    const { data } = await client.GET('/v1/auth/telegram/config');
    if (!data) throw new Error('login config is empty');
    rememberLoginState(data.state);
    url = telegramAuthUrl(data.bot_id, window.location.origin, loginPage());
  } else {
    const body = { language: pickLanguage(document.documentElement.lang), link };
    const { data } = await client.POST('/v1/auth/oauth/{provider}/start', { params: { path: { provider: service } }, body });
    if (!data) throw new Error('login address is empty');
    url = data.url;
  }
  rememberIntent(link);
  window.location.assign(url);
}

/** Что Google или Discord вернули в адресе: код и метку либо отказ (`error`), когда человек передумал. */
export interface OauthReturn {
  state: string;
  code: string | null;
}

export function readOauthReturn(search: string): OauthReturn | null {
  const params = new URLSearchParams(search);
  const state = params.get('state');
  if (!state || !(params.has('code') || params.has('error'))) return null;
  return { state, code: params.get('code') };
}
