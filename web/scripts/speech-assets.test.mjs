// Модель распознавания лежит в репозитории: сборка сайта и сервиса распознавания не должна зависеть от чужих серверов.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
const read = (path) => readFileSync(join(root, path), 'utf8');

test('пакет собирается из файлов репозитория и проходит сверку с манифестом', () => {
  const out = mkdtempSync(join(tmpdir(), 'speech-'));
  try {
    execFileSync(process.execPath, [join(root, 'web/scripts/speech-assets.mjs'), out]);
    assert.deepEqual(readdirSync(join(out, 'speech/v1')).sort(),
      ['Silero-VAD.txt', 'TinyASR.txt', 'en-ru-uk.tzf.gz', 'manifest.json', 'silero_vad.onnx.gz', 'tinyasr.wasm']);
  } finally {
    rmSync(out, { recursive: true, force: true });
  }
});

test('сборка модели не скачивает файлы, суммы в образе ASR те же, что в манифесте', () => {
  const asr = read('asr/Dockerfile');
  for (const source of [asr, read('deploy/proxy.Dockerfile'), read('web/scripts/speech-assets.mjs')]) assert.doesNotMatch(source, /https?:\/\//);
  const { files } = JSON.parse(read('web/apps/site/src/features/speech/package-manifest.json'));
  for (const { path, sha256 } of files.filter((file) => file.path.startsWith('models/'))) assert.ok(asr.includes(sha256), path);
});
