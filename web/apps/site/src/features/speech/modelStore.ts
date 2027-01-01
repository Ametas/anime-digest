import manifest from './package-manifest.json';

export function supportsLocal() {
  try {
    return window.isSecureContext && !!window.indexedDB && !!navigator.locks && !!crypto.subtle
      && typeof Worker !== 'undefined' && typeof WebAssembly !== 'undefined' && typeof DecompressionStream !== 'undefined';
  } catch { return false; }
}

export const fileSize = manifest.files.reduce((sum, file) => sum + file.size, 0);

// Один ключ для всего комплекта. Даже при нехватке места транзакция оставит предыдущую версию.
interface Model { version: string; files: Blob[] }
function transaction<T>(mode: IDBTransactionMode, action: (store: IDBObjectStore) => IDBRequest<T>) {
  return new Promise<T>((resolve, reject) => {
    const open = indexedDB.open('neksa-speech', 1);
    open.onupgradeneeded = () => open.result.createObjectStore('package');
    open.onerror = () => reject(open.error);
    open.onsuccess = () => {
      const db = open.result;
      try {
        const tx = db.transaction('package', mode);
        const request = action(tx.objectStore('package'));
        tx.oncomplete = () => resolve(request.result);
        tx.onabort = () => reject(tx.error);
      } catch (error) { reject(error); }
      finally { db.close(); }
    };
  });
}

export const installed = () => transaction('readonly', (s) => s.get('version')) as Promise<string | undefined>;
export const removePackage = () => transaction('readwrite', (s) => s.clear());

export function activate(files: Blob[], signal: AbortSignal) {
  return transaction('readwrite', (s) => {
    signal.throwIfAborted();
    const tx = s.transaction;
    const abort = () => tx.abort();
    signal.addEventListener('abort', abort, { once: true });
    const clean = () => signal.removeEventListener('abort', abort);
    tx.addEventListener('complete', clean);
    tx.addEventListener('abort', clean);
    s.put({ version: manifest.version, files } satisfies Model, 'active');
    return s.put(manifest.version, 'version');
  });
}

// Проверяем и при чтении. Доверяем только закреплённому в сборке манифесту.
async function verify(file: Blob, index: number) {
  const expected = manifest.files[index]!;
  if (file.size !== expected.size) throw Error();
  const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', await file.arrayBuffer()));
  if (Array.from(hash, (byte) => byte.toString(16).padStart(2, '0')).join('') !== expected.sha256) throw Error();
}

export async function readPackage(signal: AbortSignal) {
  const active: Model | undefined = await transaction('readonly', (s) => s.get('active'));
  if (!active || active.version !== manifest.version || active.files.length !== manifest.files.length) throw Error();
  for (const [index, blob] of active.files.entries()) {
    signal.throwIfAborted();
    await verify(blob, index);
  }
  return active.files;
}

export async function download(signal: AbortSignal, progress: (percent: number) => void) {
  const files: Blob[] = [];
  let loaded = 0;
  for (const [index, entry] of manifest.files.entries()) {
    const url = '/speech/' + manifest.version + '/' + entry.path.split('/').pop();
    const response = await fetch(url, { signal, credentials: 'omit', cache: 'no-store', redirect: 'error', mode: 'same-origin' });
    if (!response.ok || !response.body) throw Error();
    const reader = response.body.getReader();
    const bytes = new Uint8Array(entry.size);
    let offset = 0;
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      if (offset + value.length > bytes.length) { await reader.cancel(); throw Error(); }
      bytes.set(value, offset);
      offset += value.length;
      loaded += value.length;
      progress(Math.floor(100 * loaded / fileSize));
    }
    const blob = new Blob([bytes.subarray(0, offset)]);
    await verify(blob, index);
    files.push(blob);
  }
  return files;
}
