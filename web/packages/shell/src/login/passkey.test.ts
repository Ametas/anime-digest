import { afterEach, describe, expect, it, vi } from 'vitest';
import { createPasskey, decodeBase64Url, encodeBase64Url, getPasskey } from './passkey';

const buf = (...bytes: number[]) => new Uint8Array(bytes).buffer;

afterEach(() => vi.unstubAllGlobals());

function stubCredentials(impl: { create?: (o: CredentialCreationOptions) => unknown; get?: (o: CredentialRequestOptions) => unknown }) {
  vi.stubGlobal('navigator', { credentials: impl });
}

describe('base64url', () => {
  it('кодирует и читает байты туда и обратно, без паддинга и с url-safe алфавитом', () => {
    const bytes = buf(251, 255, 190, 0, 1);
    const text = encodeBase64Url(bytes);
    expect(text).toBe('-_--AAE');
    expect([...new Uint8Array(decodeBase64Url(text))]).toEqual([251, 255, 190, 0, 1]);
  });
});

describe('createPasskey', () => {
  const options = {
    challenge: encodeBase64Url(buf(1, 2, 3)),
    rp: { id: 'site.example', name: 'Anime Hub' },
    user: { id: encodeBase64Url(buf(9)), name: 'tg1', displayName: 'tg1' },
    pubKeyCredParams: [{ type: 'public-key', alg: -7 }],
    excludeCredentials: [{ type: 'public-key', id: encodeBase64Url(buf(7, 7)) }],
  };

  it('передаёт двоичные поля буферами и возвращает ответ в base64url', async () => {
    let seen: PublicKeyCredentialCreationOptions | undefined;
    stubCredentials({
      create: (o) => {
        seen = o.publicKey;
        return { rawId: buf(5, 6), response: { clientDataJSON: buf(1), attestationObject: buf(2) } };
      },
    });
    const result = await createPasskey(options);
    expect(result).toEqual({ id: encodeBase64Url(buf(5, 6)), client_data_json: encodeBase64Url(buf(1)), attestation_object: encodeBase64Url(buf(2)) });
    expect([...new Uint8Array(seen!.challenge as ArrayBuffer)]).toEqual([1, 2, 3]);
    expect([...new Uint8Array(seen!.user.id as ArrayBuffer)]).toEqual([9]);
    expect([...new Uint8Array(seen!.excludeCredentials![0]!.id as ArrayBuffer)]).toEqual([7, 7]);
    expect(seen!.rp.id).toBe('site.example');
  });

  it('отказ человека — null, а сбой другого рода — ошибка', async () => {
    stubCredentials({ create: () => Promise.reject(new DOMException('no', 'NotAllowedError')) });
    expect(await createPasskey(options)).toBeNull();
    stubCredentials({ create: () => Promise.reject(new DOMException('boom', 'SecurityError')) });
    await expect(createPasskey(options)).rejects.toThrow('boom');
    stubCredentials({ create: () => null });
    expect(await createPasskey(options)).toBeNull();
  });
});

describe('getPasskey', () => {
  const options = { challenge: encodeBase64Url(buf(4)), rpId: 'site.example', allowCredentials: [{ type: 'public-key', id: encodeBase64Url(buf(8)) }] };

  it('передаёт challenge и допустимые ключи буферами, возвращает подпись в base64url', async () => {
    let seen: PublicKeyCredentialRequestOptions | undefined;
    stubCredentials({
      get: (o) => {
        seen = o.publicKey;
        return { rawId: buf(8), response: { clientDataJSON: buf(1), authenticatorData: buf(2), signature: buf(3) } };
      },
    });
    const result = await getPasskey(options);
    expect(result).toEqual({
      id: encodeBase64Url(buf(8)),
      client_data_json: encodeBase64Url(buf(1)),
      authenticator_data: encodeBase64Url(buf(2)),
      signature: encodeBase64Url(buf(3)),
    });
    expect([...new Uint8Array(seen!.challenge as ArrayBuffer)]).toEqual([4]);
    expect([...new Uint8Array(seen!.allowCredentials![0]!.id as ArrayBuffer)]).toEqual([8]);
  });

  it('отмена — null', async () => {
    stubCredentials({ get: () => Promise.reject(new DOMException('no', 'AbortError')) });
    expect(await getPasskey(options)).toBeNull();
  });
});
