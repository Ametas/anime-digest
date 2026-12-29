import assert from 'node:assert/strict';
import { test } from 'node:test';
import { animeShell, SHELF } from './anime-shell.mjs';

const index = '<!doctype html><html lang="ru"><head><meta charset="utf-8" />\n    <title>Neksa</title>\n<script type="module" src="/assets/index-A.js"></script></head><body><div id="root"></div></body></html>';

test('оболочка: без своего заголовка, подзапрос в head, тело в корне, скрипты сборки на месте', () => {
  const shell = animeShell(index);
  assert.ok(!shell.includes('<title>'));
  assert.ok(shell.includes('"/api/v1/public/pages/%s/%s?lang=%s" (placeholder "http.regexp.title.2") (placeholder "http.regexp.title.3") $l'));
  // язык страницы — по приставке `/en` в пути
  assert.ok(shell.startsWith('{{$l := "ru"}}{{if placeholder "http.regexp.title.1"}}{{$l = "en"}}{{end}}<!doctype html><html lang="{{$l}}">'));
  assert.ok(shell.includes('{{httpError 404}}'));
  assert.ok(shell.includes('{{index $p 0}}</head>'));
  assert.ok(shell.includes('<div id="root">{{index $p 1}}</div>{{if gt (len $p) 2}}{{index $p 2}}{{end}}'));
  assert.ok(shell.includes('<script type="module" src="/assets/index-A.js"></script>'));
});

test('оболочка полки: тот же вид, подзапрос по адресу полки', () => {
  const shell = animeShell(index, SHELF);
  assert.ok(shell.includes('(httpInclude (printf "/api/v1/public/pages/shelf?address=%s&lang=%s" (placeholder "http.regexp.shelf.2") $l))'));
  assert.ok(shell.includes('{{httpError 404}}') && !shell.includes('regexp.title'));
});

test('сборка с «{{» или без пустого корня — ошибка, а не тихо сломанная страница', () => {
  assert.throws(() => animeShell(index.replace('Neksa', '{{x}}')));
  assert.throws(() => animeShell(index.replace(' lang="ru"', '')));
  assert.throws(() => animeShell(index.replace('<div id="root"></div>', '<div id="root">x</div>')));
});
