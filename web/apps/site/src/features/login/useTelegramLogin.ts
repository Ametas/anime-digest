import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { pickLanguage } from '@anime-hub/i18n';
import {
  clearHash,
  type LoginErrorCode,
  loginErrorFromProblem,
  readTelegramResult,
  rememberLoginState,
  type TelegramFields,
  takeLoginState,
  telegramAuthUrl,
} from '@anime-hub/shell';
import { useCallback, useEffect, useState } from 'react';
import { loginPage } from '../session';

type Phase =
  | { kind: 'idle' }
  | { kind: 'redirecting' }
  | { kind: 'checking' }
  | { kind: 'failed'; code: LoginErrorCode }
  | { kind: 'unavailable' };

type Outcome = { ok: true } | { ok: false; code: LoginErrorCode };

/** Поля входа одноразовые, а React в dev-режиме вызывает эффект дважды: обмен делается один раз, второй вызов подхватывает тот же результат. */
let current: Promise<Outcome> | null = null;

async function submit(fields: TelegramFields): Promise<Outcome> {
  try {
    await createSiteClient().POST('/v1/auth/telegram/login', { body: { state: takeLoginState(), fields, language: pickLanguage(document.documentElement.lang) } });
    return { ok: true };
  } catch (error) {
    const code = error instanceof ApiError ? loginErrorFromProblem(error.status, { extra: error.extra }) : 'internal';
    return { ok: false, code };
  }
}

/** Возврат из Telegram: достаёт поля из адреса, убирает их оттуда и присылает в API. Без полей в адресе — подхватывает уже начатый обмен. */
function takeReturn(): Promise<Outcome> | null {
  const fields = readTelegramResult(window.location.hash);
  if (fields) {
    clearHash();
    const attempt = submit(fields).finally(() => {
      if (current === attempt) current = null;
    });
    current = attempt;
  }
  return current;
}

/** После входа на главную. Метка говорит учёту посещений, что человек пришёл не по прямой ссылке; из адреса её сразу убирает `readArrival`. */
const AFTER_LOGIN = '/?from=login';

/**
 * Вход через Telegram: кнопка берёт у API номер бота и метку, запоминает метку во вкладке и уходит в Telegram;
 * по возвращении (`#tgAuthResult` в адресе) поля и метка уходят в API, при успехе открывается главная.
 */
export function useTelegramLogin() {
  const [phase, setPhase] = useState<Phase>(() => (readTelegramResult(window.location.hash) ? { kind: 'checking' } : { kind: 'idle' }));

  useEffect(() => {
    const attempt = takeReturn();
    if (!attempt) return;
    let alive = true;
    void attempt.then((outcome) => {
      if (!alive) return;
      if (outcome.ok) window.location.replace(AFTER_LOGIN);
      else setPhase({ kind: 'failed', code: outcome.code });
    });
    return () => {
      alive = false;
    };
  }, []);

  const start = useCallback(async () => {
    setPhase({ kind: 'redirecting' });
    try {
      const { data } = await createSiteClient().GET('/v1/auth/telegram/config');
      if (!data) throw new Error('login config is empty');
      rememberLoginState(data.state);
      window.location.assign(telegramAuthUrl(data.bot_id, window.location.origin, loginPage()));
    } catch (error) {
      setPhase(error instanceof ApiError && error.status === 429 ? { kind: 'failed', code: 'rate' } : { kind: 'unavailable' });
    }
  }, []);

  return { phase, start };
}
