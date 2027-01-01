import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { pickLanguage } from '@anime-hub/i18n';
import { type LoginErrorCode, loginErrorFromProblem, readTelegramResult, takeLoginState } from '@anime-hub/shell';
import { useCallback, useEffect, useState } from 'react';
import { goToService, type LoginService, readIntent, readOauthReturn } from './model';

type Phase =
  | { kind: 'idle' }
  | { kind: 'redirecting'; service: LoginService }
  | { kind: 'checking' }
  | { kind: 'merge' }
  | { kind: 'failed'; code: LoginErrorCode }
  | { kind: 'unavailable' };

type Outcome = { ok: true } | { ok: false; code: LoginErrorCode };

/** Подтверждение одноразовое, а React в dev-режиме вызывает эффект дважды: обмен делается один раз, второй вызов подхватывает тот же результат. */
let current: Promise<Outcome> | null = null;

const hasReturn = () => readTelegramResult(window.location.hash) !== null || readOauthReturn(window.location.search) !== null;

/** Возврат от сервиса: `null` — в адресе ничего нет. Обмен начинается только при вызове полученной функции. */
function readReturn(link: boolean): (() => Promise<unknown>) | LoginErrorCode | null {
  const client = createSiteClient();
  const fields = readTelegramResult(window.location.hash);
  if (fields) {
    const body = { state: takeLoginState(), fields, language: pickLanguage(document.documentElement.lang) };
    return () => client.POST(link ? '/v1/auth/telegram/link' : '/v1/auth/telegram/login', { body });
  }
  const oauth = readOauthReturn(window.location.search);
  if (!oauth) return null;
  const { state, code } = oauth;
  return code ? () => client.POST('/v1/auth/oauth/finish', { body: { state, code } }) : 'denied';
}

export function loginErrorOf(error: unknown): LoginErrorCode {
  return error instanceof ApiError ? loginErrorFromProblem(error.status, { extra: error.extra }) : 'internal';
}

async function submit(send: () => Promise<unknown>): Promise<Outcome> {
  try {
    await send();
    return { ok: true };
  } catch (error) {
    return { ok: false, code: loginErrorOf(error) };
  }
}

/** Убирает подтверждение из адреса, не оставляя его в истории, и присылает в API. Без него в адресе подхватывает уже начатый обмен. */
function takeReturn(link: boolean): Promise<Outcome> | null {
  const found = readReturn(link);
  if (found) {
    window.history.replaceState(null, '', window.location.pathname);
    const attempt = (typeof found === 'string' ? Promise.resolve<Outcome>({ ok: false, code: found }) : submit(found)).finally(() => {
      if (current === attempt) current = null;
    });
    current = attempt;
  }
  return current;
}

/** После входа на главную. Метка говорит учёту посещений, что человек пришёл не по прямой ссылке; из адреса её сразу убирает `readArrival`. */
const AFTER_LOGIN = '/?from=login';
/** Привязывают из настроек, туда и возвращаемся. */
export const AFTER_LINK = '/?settings=account';

/** Страница входа: кнопка уводит к сервису, а по возвращении подтверждение уходит в API и открывается сайт. */
export function useLogin() {
  const [{ link }] = useState(readIntent);
  const [phase, setPhase] = useState<Phase>(() => (hasReturn() ? { kind: 'checking' } : { kind: 'idle' }));

  useEffect(() => {
    const attempt = takeReturn(link);
    if (!attempt) return;
    let alive = true;
    void attempt.then((outcome) => {
      if (!alive) return;
      if (outcome.ok) window.location.replace(link ? AFTER_LINK : AFTER_LOGIN);
      else if (outcome.code === 'merge') setPhase({ kind: 'merge' });
      else setPhase({ kind: 'failed', code: outcome.code });
    });
    return () => {
      alive = false;
    };
  }, [link]);

  const start = useCallback(async (service: LoginService) => {
    setPhase({ kind: 'redirecting', service });
    try {
      await goToService(service);
    } catch (error) {
      setPhase(error instanceof ApiError && error.status === 429 ? { kind: 'failed', code: 'rate' } : { kind: 'unavailable' });
    }
  }, []);

  return { phase, start, /** Не вышло привязать сервис: человек уже вошёл, кнопки входа ему не нужны. */ linking: link && phase.kind === 'failed' };
}
