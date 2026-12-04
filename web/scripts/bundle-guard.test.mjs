import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { findAdminTraces } from './bundle-guard.mjs';

test('чистый бандл проходит', () => {
  const dir = mkdtempSync(join(tmpdir(), 'bg-'));
  writeFileSync(join(dir, 'a.js'), 'console.log("site","/v1/diary")');
  assert.deepEqual(findAdminTraces(dir), []);
});

test('админский маркер и путь /v1/admin ловятся', () => {
  const dir = mkdtempSync(join(tmpdir(), 'bg-'));
  writeFileSync(join(dir, 'a.js'), 'fetch("/v1/admin/users")');
  writeFileSync(join(dir, 'b.js'), 'x="anime-hub-admin-bundle"');
  assert.equal(findAdminTraces(dir).length, 2);
});
