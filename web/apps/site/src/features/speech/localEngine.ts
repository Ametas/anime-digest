import { changes } from './preference';
import { readPackage } from './modelStore';
import manifest from './package-manifest.json';
import type { SpeechRecognizer } from './recognizer';

let engine: Worker | undefined;
let loading: Promise<Worker> | undefined;
let idle: number | undefined;
let lifetime = new AbortController();

export function release() {
  window.clearTimeout(idle);
  lifetime.abort();
  lifetime = new AbortController();
  engine?.terminate();
  engine = undefined;
  loading = undefined;
}

function scheduleRelease() {
  window.clearTimeout(idle);
  idle = window.setTimeout(release, 180_000);
}

function call(worker: Worker, input: { files: Blob[] } | { pcm: ArrayBuffer; lang: string }, signal: AbortSignal) {
  return new Promise<string>((resolve, reject) => {
    signal.throwIfAborted();
    // У каждой операции собственный обратный порт. Сообщения окна в него не попадают.
    const { port1, port2 } = new MessageChannel();
    const clean = () => {
      window.clearTimeout(timeout);
      signal.removeEventListener('abort', fail);
      worker.removeEventListener('error', fail);
      port1.close();
    };
    function fail() { clean(); reject(Error()); }
    function receive(event: MessageEvent) {
      if (event.target !== port1) return;
      clean();
      if (typeof event.data.text === 'string') resolve(event.data.text);
      else reject(Error());
    }
    const timeout = window.setTimeout(fail, 60_000);
    signal.addEventListener('abort', fail, { once: true });
    worker.addEventListener('error', fail);
    port1.onmessageerror = fail;
    port1.onmessage = receive;
    try { worker.postMessage(input, 'pcm' in input ? [port2, input.pcm] : [port2]); }
    catch { fail(); }
  });
}

async function start(files: Blob[], signal: AbortSignal) {
  signal.throwIfAborted();
  const worker = new Worker('/speech/' + manifest.version + '/recognizer.js');
  try {
    await call(worker, { files }, signal);
    return worker;
  } catch (error) { worker.terminate(); throw error; }
}

export async function probe(files: Blob[], signal: AbortSignal) {
  // При переустановке не держим две распакованные модели в одной вкладке.
  release();
  const worker = await start(files, signal);
  worker.terminate();
}

async function load(signal: AbortSignal) {
  const worker = await start(await readPackage(signal), signal);
  if (signal.aborted) { worker.terminate(); throw Error(); }
  engine = worker;
  scheduleRelease();
  return worker;
}

export function prepare() {
  const signal = lifetime.signal;
  loading ??= load(signal).catch((error: unknown) => {
    if (!signal.aborted) release();
    throw error;
  });
  return loading;
}

export const localRecognizer: SpeechRecognizer = {
  async transcribe(pcm, lang, signal) {
    signal.throwIfAborted();
    const current = lifetime.signal;
    // Синхронный WASM нельзя прервать сообщением. Отмена завершает Worker целиком.
    signal.addEventListener('abort', release, { once: true });
    try {
      const worker = await prepare();
      current.throwIfAborted();
      window.clearTimeout(idle);
      const text = await call(worker, { pcm, lang }, current);
      scheduleRelease();
      return text;
    } catch (error) {
      if (!current.aborted) release();
      throw error;
    } finally { signal.removeEventListener('abort', release); }
  },
};

changes.addEventListener('change', release);
changes.addEventListener('unload', release);
window.addEventListener('pagehide', release);
