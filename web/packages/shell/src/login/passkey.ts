/**
 * Passkey (WebAuthn) в браузере: перевод параметров сервера (двоичные поля в base64url) в вызов `navigator.credentials` и обратно.
 * Сервер просит один алгоритм (ES256) и обязательное подтверждение пользователя, поэтому здесь ничего не решается: только перекодирование.
 * Отмену человеком (закрыл окно, не подтвердил) возвращаем как `null`, а не ошибкой: это не сбой.
 */

type Json = Record<string, unknown>;

/** Ответ `navigator.credentials.create`, поля в base64url: как ждёт `POST /v1/admin/passkeys` (без имени ключа). */
export interface PasskeyRegistration {
  id: string;
  client_data_json: string;
  attestation_object: string;
}

/** Ответ `navigator.credentials.get`, поля в base64url: как ждёт `POST /v1/auth/access/passkey/verify`. */
export interface PasskeyAssertion {
  id: string;
  client_data_json: string;
  authenticator_data: string;
  signature: string;
}

export function decodeBase64Url(value: string): ArrayBuffer {
  const b64 = value.replace(/-/g, '+').replace(/_/g, '/');
  const bytes = Uint8Array.from(atob(b64 + '='.repeat((4 - (b64.length % 4)) % 4)), (c) => c.charCodeAt(0));
  return bytes.buffer;
}

export function encodeBase64Url(buffer: ArrayBuffer): string {
  let binary = '';
  for (const byte of new Uint8Array(buffer)) binary += String.fromCharCode(byte);
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

/** Браузер умеет WebAuthn (нужен защищённый контекст: https или localhost). */
export function isPasskeySupported(): boolean {
  return typeof window !== 'undefined' && !!window.PublicKeyCredential && !!navigator.credentials;
}

const descriptors = (list: unknown) =>
  (Array.isArray(list) ? (list as Json[]) : []).map((item) => ({ ...item, id: decodeBase64Url(String(item.id)) }));

function isCancelled(error: unknown): boolean {
  return error instanceof DOMException && (error.name === 'NotAllowedError' || error.name === 'AbortError');
}

/** Создаёт ключ по параметрам `options` с сервера. `null` — человек отказался. */
export async function createPasskey(options: Json): Promise<PasskeyRegistration | null> {
  const user = options.user as Json;
  const publicKey = {
    ...options,
    challenge: decodeBase64Url(String(options.challenge)),
    user: { ...user, id: decodeBase64Url(String(user.id)) },
    excludeCredentials: descriptors(options.excludeCredentials),
  } as unknown as PublicKeyCredentialCreationOptions;
  try {
    const credential = (await navigator.credentials.create({ publicKey })) as PublicKeyCredential | null;
    if (!credential) return null;
    const response = credential.response as AuthenticatorAttestationResponse;
    return {
      id: encodeBase64Url(credential.rawId),
      client_data_json: encodeBase64Url(response.clientDataJSON),
      attestation_object: encodeBase64Url(response.attestationObject),
    };
  } catch (error) {
    if (isCancelled(error)) return null;
    throw error;
  }
}

/** Подтверждает вход ключом по параметрам `options` с сервера. `null` — человек отказался. */
export async function getPasskey(options: Json): Promise<PasskeyAssertion | null> {
  const publicKey = {
    ...options,
    challenge: decodeBase64Url(String(options.challenge)),
    allowCredentials: descriptors(options.allowCredentials),
  } as unknown as PublicKeyCredentialRequestOptions;
  try {
    const credential = (await navigator.credentials.get({ publicKey })) as PublicKeyCredential | null;
    if (!credential) return null;
    const response = credential.response as AuthenticatorAssertionResponse;
    return {
      id: encodeBase64Url(credential.rawId),
      client_data_json: encodeBase64Url(response.clientDataJSON),
      authenticator_data: encodeBase64Url(response.authenticatorData),
      signature: encodeBase64Url(response.signature),
    };
  } catch (error) {
    if (isCancelled(error)) return null;
    throw error;
  }
}
