import assert from 'node:assert/strict';
import { test } from 'node:test';
import { advisories, evaluate } from './audit-guard.mjs';

const report = (...items) => ({ advisories: Object.fromEntries(items.map((a, i) => [String(i), { github_advisory_id: a.id, severity: a.severity, module_name: a.pkg, title: a.title ?? 't' }])) });
const NOW = new Date('2026-12-05T10:00:00Z');
const none = report();

test('чистый отчёт проходит', () => {
  assert.deepEqual(evaluate({ prod: none, all: none }, [], NOW), { failures: [], warnings: [] });
});

test('находка в бандле роняет сторожа начиная с moderate, low — предупреждение', () => {
  const mod = report({ id: 'GHSA-1', severity: 'moderate', pkg: 'react' });
  assert.equal(evaluate({ prod: mod, all: mod }, [], NOW).failures.length, 1);
  const low = report({ id: 'GHSA-2', severity: 'low', pkg: 'react' });
  const r = evaluate({ prod: low, all: low }, [], NOW);
  assert.equal(r.failures.length, 0);
  assert.equal(r.warnings.length, 1);
});

test('в инструментах разработки падаем на high и critical, moderate — предупреждение', () => {
  const dev = report({ id: 'GHSA-3', severity: 'moderate', pkg: 'glob' }, { id: 'GHSA-4', severity: 'high', pkg: 'cross-spawn' }, { id: 'GHSA-5', severity: 'critical', pkg: 'cross-spawn' });
  const r = evaluate({ prod: none, all: dev }, [], NOW);
  assert.equal(r.failures.length, 2);
  assert.equal(r.warnings.length, 1);
});

test('разрешение со сроком гасит находку, истёкшее — нет', () => {
  const dev = report({ id: 'GHSA-6', severity: 'critical', pkg: 'cross-spawn' });
  const ok = evaluate({ prod: none, all: dev }, [{ id: 'GHSA-6', until: '2026-12-14', reason: 'ждём' }], NOW);
  assert.deepEqual(ok.failures, []);
  assert.match(ok.warnings[0], /разрешено до 2026-12-14/);
  const late = evaluate({ prod: none, all: dev }, [{ id: 'GHSA-6', until: '2026-12-04', reason: 'ждём' }], NOW);
  assert.equal(late.failures.length, 1);
  assert.match(late.failures[0], /срок разрешения истёк/);
  // последний день срока ещё действует
  assert.deepEqual(evaluate({ prod: none, all: dev }, [{ id: 'GHSA-6', until: '2026-12-05' }], NOW).failures, []);
});

test('разрешение не спасает находку в бандле после срока и не нужно, если находки нет', () => {
  const mod = report({ id: 'GHSA-7', severity: 'high', pkg: 'react' });
  assert.equal(evaluate({ prod: mod, all: mod }, [{ id: 'GHSA-7', until: '2026-01-01' }], NOW).failures.length, 1);
  const r = evaluate({ prod: none, all: none }, [{ id: 'GHSA-8', until: '2027-01-01' }], NOW);
  assert.deepEqual(r.failures, []);
  assert.match(r.warnings[0], /больше не нужна/);
});

test('advisories читает формат pnpm audit, пустой отчёт даёт пустой список', () => {
  assert.deepEqual(advisories({}), []);
  assert.deepEqual(advisories(report({ id: 'GHSA-9', severity: 'low', pkg: 'x', title: 'T' })), [{ id: 'GHSA-9', severity: 'low', pkg: 'x', title: 'T' }]);
});
