import { Blob as NodeBlob } from 'node:buffer';
import { webcrypto } from 'node:crypto';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { download } from './modelStore';

vi.mock('./package-manifest.json', () => ({
  default: {
    version: 'v1',
    files: [{ path: 'example/file', size: 3, sha256: 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad' }],
  },
}));

beforeEach(() => {
  vi.stubGlobal('crypto', webcrypto);
  vi.stubGlobal('Blob', NodeBlob);
});
afterEach(() => { vi.unstubAllGlobals(); });

describe('установка пакета распознавания', () => {
  it('запрашивает файлы только у сайта без cookies и проверяет хеш', async () => {
    const fetch = vi.fn(async () => new Response('abc'));
    vi.stubGlobal('fetch', fetch);
    const signal = new AbortController().signal;
    const progress = vi.fn();
    const [file] = await download(signal, progress);
    expect(fetch).toHaveBeenCalledWith('/speech/v1/file', { signal, mode: 'same-origin', cache: 'no-store', credentials: 'omit', redirect: 'error' });
    expect(await file!.text()).toBe('abc');
    expect(progress).toHaveBeenLastCalledWith(100);
  });

  it.each(['a', 'abcd', 'abd'])('отвергает повреждённый файл %s', async (value) => {
    vi.stubGlobal('fetch', async () => new Response(value));
    await expect(download(new AbortController().signal, vi.fn())).rejects.toThrow();
  });
});
