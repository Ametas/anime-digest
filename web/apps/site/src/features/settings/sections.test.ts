import { describe, expect, it } from 'vitest';
import { parentOf, placeOf, sectionOf } from './sections';

describe('разделы настроек', () => {
  it('прежняя ссылка и незнакомое значение открывают список', () => {
    for (const raw of ['1', '', 'constructor', null]) expect(placeOf(raw)).toBe('root');
    expect(placeOf('subs')).toBe('subs');
  });

  it('на широкой шторке вложенный экран открывает свой раздел', () => {
    expect(['root', 'subs', 'mascot', 'lang'].map((p) => sectionOf(placeOf(p)))).toEqual(['account', 'notify', 'look', 'lang']);
  });

  it('«Назад» из вложенного экрана ведёт в раздел, из раздела — в список', () => {
    expect([parentOf('mascot'), parentOf('look')]).toEqual(['look', 'root']);
  });
});
