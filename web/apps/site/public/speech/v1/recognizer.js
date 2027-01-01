/* global self */
// Однопоточный TinyASR. Worker получает проверенный пакет и PCM только от страницы.
// У него нет доступа к сети. Владельцем памяти WASM остаётся один экземпляр Worker.
'use strict';
let api;
let model;
const decoder = new TextDecoder();

function put(bytes) {
  const address = api.tinyasr_alloc(bytes.length);
  new Uint8Array(api.memory.buffer, address, bytes.length).set(bytes);
  return address;
}

async function unpack(blob) {
  const stream = blob.stream().pipeThrough(new DecompressionStream('gzip'));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

async function prepare([wasm, weights, vad]) {
  const { instance } = await WebAssembly.instantiate(await wasm.arrayBuffer(), { env: { now: () => performance.now() } });
  api = instance.exports;
  const a = await unpack(weights);
  const v = await unpack(vad);
  const ap = put(a);
  const vp = put(v);
  const error = api.tinyasr_alloc(256);
  model = api.tinyasr_load(ap, a.length, vp, v.length, error, 256);
  api.tinyasr_dealloc(ap, a.length);
  api.tinyasr_dealloc(vp, v.length);
  api.tinyasr_dealloc(error, 256);
  if (!model) throw Error();
}

function words(file) {
  let text = '';
  for (let ptr; (ptr = api.tinyasr_file_next(file));) {
    const bytes = new Uint8Array(api.memory.buffer);
    const end = bytes.indexOf(0, ptr);
    if (end < 0) throw Error();
    for (const word of JSON.parse(decoder.decode(bytes.subarray(ptr, end)))) {
      text += (word.join ? '' : ' ') + word.text;
    }
  }
  return text;
}

function transcribe(pcm, lang) {
  if (!model || !pcm.byteLength || pcm.byteLength > 960000 || !/^(ru|en|uk)$/.test(lang)) throw Error();
  const samples = new Int16Array(pcm);
  const language = new TextEncoder().encode(lang + '\0');
  const ptr = put(language);
  const error = api.tinyasr_alloc(256);
  const file = api.tinyasr_file_new(model, ptr, 4, error, 256);
  api.tinyasr_dealloc(ptr, language.length);
  api.tinyasr_dealloc(error, 256);
  if (!file) throw Error();
  const length = Math.min(80000, samples.length);
  const address = api.tinyasr_alloc(length * 4);
  let text = '';
  try {
    for (let start = 0; start < samples.length; start += length) {
      // После вызова WASM память могла вырасти, создаём представление заново.
      const chunk = new Float32Array(api.memory.buffer, address, Math.min(length, samples.length - start));
      for (let i = 0; i < chunk.length; i++) chunk[i] = samples[start + i] / 32768;
      api.tinyasr_file_push(file, address, chunk.length);
      text += words(file);
    }
    api.tinyasr_file_finish(file);
    return (text + words(file)).trim();
  } finally {
    samples.fill(0);
    new Float32Array(api.memory.buffer, address, length).fill(0);
    api.tinyasr_dealloc(address, length * 4);
    api.tinyasr_file_free(file);
  }
}

self.onmessage = async ({ data, ports: [reply] }) => {
  try {
    if (data.files) await prepare(data.files);
    const text = data.files ? '' : transcribe(data.pcm, data.lang);
    reply.postMessage({ text });
  } catch {
    reply.postMessage({ failed: true });
  } finally {
    reply.close();
  }
};
