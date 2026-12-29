import commonEn from '@anime-hub/i18n/locales/en/common.json';
import commonRu from '@anime-hub/i18n/locales/ru/common.json';
import { describe, expect, it } from 'vitest';
import en from '../../locales/en/site.json';
import ru from '../../locales/ru/site.json';

/** Все строки словаря: путь → текст. Формы числа сводим к одному имени: у языков их разное количество. */
function lines(node: unknown, path = ''): [string, string][] {
  if (typeof node === 'string') return [[path.replace(/_(one|few|many|other)$/, '_#'), node]];
  return Object.entries(node ?? {}).flatMap(([k, v]) => lines(v, path ? `${path}.${k}` : k));
}
const slots = (text: string) => [...new Set(text.match(/\{\{\w+\}\}/g))].sort().join();
/** Есть только в английском: по-русски эти слова приходят из API. */
const FROM_API = /^(tagNames|plan\.feature\.recommend|awards\.rule|docs\.sources\.names)\./;

describe.each([['site', ru, en], ['common', commonRu, commonEn]])('английский словарь: %s', (_, russian, english) => {
  const from = new Map(lines(russian));
  const to = lines(english);

  it('переведено всё, и ничего лишнего', () => {
    const got = new Set(to.map(([k]) => k));
    expect([...from.keys()].filter((k) => !got.has(k))).toEqual([]);
    expect([...got].filter((k) => !from.has(k) && !FROM_API.test(k))).toEqual([]);
  });

  it('в строках те же подстановки и ни одной русской буквы', () => {
    expect(to.filter(([k, text]) => from.has(k) && slots(text) !== slots(from.get(k) ?? '')).map(([k]) => k)).toEqual([]);
    // своё название язык пишет сам
    expect(to.filter(([k, text]) => /[а-яё]/i.test(text) && k !== 'settings.language.ru').map(([k]) => k)).toEqual([]);
  });
});
