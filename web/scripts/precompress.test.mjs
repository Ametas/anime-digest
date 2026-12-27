import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { brotliDecompressSync } from 'node:zlib';
import { precompress } from './precompress.mjs';

test('сжимает текстовую статику и не трогает HTML, картинки и мелочь', () => {
  const dir = mkdtempSync(join(tmpdir(), 'precompress-'));
  try {
    const text = 'const слово = "повтор";\n'.repeat(200);
    mkdirSync(join(dir, 'assets'));
    for (const [name, body] of [['assets/a.js', text], ['assets/b.css', text], ['assets/tiny.js', 'x'], ['index.html', text], ['assets/c.webp', text]]) writeFileSync(join(dir, name), body);
    const total = precompress(dir);
    assert.equal(total.files, 2);
    assert.ok(total.after < total.before);
    assert.equal(brotliDecompressSync(readFileSync(join(dir, 'assets/a.js.br'))).toString(), text);
    for (const name of ['assets/tiny.js', 'index.html', 'assets/c.webp']) assert.ok(!existsSync(join(dir, `${name}.br`)), name);
    // повторный запуск не сжимает сжатое
    assert.equal(precompress(dir).files, 2);
    assert.ok(!existsSync(join(dir, 'assets/a.js.br.br')));
  } finally {
    rmSync(dir, { recursive: true });
  }
});
