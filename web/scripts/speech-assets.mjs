// Сборка статического пакета для proxy. Не требует запущенного серверного ASR.
import { createHash } from 'node:crypto';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { basename, join } from 'node:path';

const manifest = JSON.parse(await readFile(new URL('../apps/site/src/features/speech/package-manifest.json', import.meta.url), 'utf8'));
const dest = join(process.argv[2] ?? 'apps/site/dist', 'speech', manifest.version);
await mkdir(dest, { recursive: true });
for (const { path, size, sha256 } of manifest.files) {
  const name = basename(path);
  const bytes = process.argv[3] ? await readFile(join(process.argv[3], name)) : await download(path);
  if (bytes.length !== size || createHash('sha256').update(bytes).digest('hex') !== sha256) throw Error('Invalid speech asset: ' + name);
  await writeFile(join(dest, name), bytes);
}
for (const name of ['TinyASR', 'Silero-VAD']) {
  const license = await readFile(new URL('../../asr/licenses/' + name + '.txt', import.meta.url));
  await writeFile(join(dest, name + '.txt'), license);
}
await writeFile(join(dest, 'manifest.json'), JSON.stringify(manifest));

async function download(path) {
  const response = await fetch('https://raw.githubusercontent.com/dkaraush/tinyasr/' + manifest.revision + '/' + path,
    { redirect: 'error', signal: AbortSignal.timeout(120000) });
  if (!response.ok) throw Error('Cannot fetch ' + path + ' (' + response.status + ')');
  return Buffer.from(await response.arrayBuffer());
}
