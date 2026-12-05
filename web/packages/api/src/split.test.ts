import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const read = (name: string) => readFileSync(new URL(`./${name}`, import.meta.url), 'utf8');

describe('деление OpenAPI на публичную и админскую часть', () => {
  it('в типах сайта нет админских путей', () => {
    expect(read('site.gen.ts')).not.toMatch(/\/v1\/admin|\/v1\/auth\/admin/);
  });

  it('в админских типах нет публичных путей, только админские', () => {
    const admin = read('admin.gen.ts');
    const paths = [...admin.matchAll(/^ {4}"(\/[^"]+)": \{/gm)].map((m) => m[1]);
    expect(paths.length).toBeGreaterThan(0);
    expect(paths.every((p) => /^\/v1\/(auth\/)?admin(\/|$)/.test(p ?? ''))).toBe(true);
  });
});
