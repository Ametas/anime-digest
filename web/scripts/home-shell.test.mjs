import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { homeShell } from './home-shell.mjs';

const index = '<!doctype html><html lang="ru"><head><title>Neksa</title><script type="module" src="/assets/index-A.js"></script></head><body><div id="root"></div></body></html>';
const texts = (lang) => JSON.parse(readFileSync(fileURLToPath(new URL(`../apps/site/locales/${lang}/site.json`, import.meta.url)), 'utf8')).landing;
const landing = texts('ru');

test('главная гостя: заголовок, описание, текст лендинга и вопросы видны без скриптов', () => {
  const html = homeShell(index, landing);
  assert.equal(html.match(/<title>/g).length, 1);
  assert.ok(html.includes(`<title>${landing.meta.title}</title><meta name="description"`));
  assert.ok(html.includes(`<h1>${landing.hero.title}</h1>`));
  for (const { q, a } of landing.faq.items) assert.ok(html.includes(`<h3>${q}</h3><p>${a}</p>`), q);
  for (const key of ['schedule', 'recs', 'mascot', 'frame', 'friends']) assert.ok(html.includes(landing.features[key].title), key);
  assert.ok(html.includes('(httpInclude "/api/v1/public/pages/home?lang=ru")'));
  assert.ok(html.includes('<script type="module" src="/assets/index-A.js"></script>'));
  // в шаблоне только наши подстановки
  assert.deepEqual(html.match(/\{\{.*?\}\}/g).map((x) => x.slice(2, 6)), ['$p :', 'inde', 'inde', 'if g', 'inde', 'end}']);
});

test('английская главная: свой язык, тексты и подзапрос', () => {
  const html = homeShell(index, texts('en'), 'en');
  assert.ok(html.includes('<html lang="en">') && html.includes('pages/home?lang=en'));
  assert.doesNotMatch(html, /[а-яё]/i);
});

test('разметка и подстановки из переводов не проходят в шаблон', () => {
  const broken = (title) => ({ ...landing, hero: { ...landing.hero, title } });
  assert.ok(homeShell(index, broken('<b>x</b>')).includes('&lt;b&gt;x&lt;/b&gt;'));
  assert.throws(() => homeShell(index, broken('{{count}}')));
  assert.throws(() => homeShell(index, broken(undefined)));
});
