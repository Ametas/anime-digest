import { renderHook } from '@testing-library/react';
import { createElement, type ReactNode } from 'react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it } from 'vitest';
import { commonResources, createI18n, pickLanguage, useFormat } from './index';

describe('i18n', () => {
  it('склонение русских числительных идёт из ресурсов', async () => {
    const i = await createI18n(commonResources);
    expect([1, 2, 5, 21, 11].map((count) => i.t('episodes', { count }))).toEqual(['1 серия', '2 серии', '5 серий', '21 серия', '11 серий']);
  });

  it('язык берём из настройки пользователя, незнакомый заменяем русским', () => {
    expect(pickLanguage('ru-RU')).toBe('ru');
    expect(pickLanguage('en')).toBe('en');
    expect(pickLanguage('xx')).toBe('ru');
    expect(pickLanguage(undefined)).toBe('ru');
  });

  it('числа и даты форматируются по языку через Intl', async () => {
    const i = await createI18n(commonResources);
    const wrapper = ({ children }: { children: ReactNode }) => createElement(I18nextProvider, { i18n: i }, children);
    const { result } = renderHook(() => useFormat(), { wrapper });
    expect(result.current.number(1204)).toMatch(/^1[\s\u00a0\u202f]204$/);
    expect(result.current.date('2026-12-04')).toContain('2026');
  });

  it('время и календарные дни не зависят от пояса браузера: пояс задаётся явно, день читается как есть', async () => {
    const i = await createI18n(commonResources);
    const wrapper = ({ children }: { children: ReactNode }) => createElement(I18nextProvider, { i18n: i }, children);
    const { result } = renderHook(() => useFormat(), { wrapper });
    expect(result.current.time('2026-12-04T18:30:00Z', 'Asia/Tokyo')).toBe('03:30');
    expect(result.current.time('2026-12-04T18:30:00Z', 'UTC')).toBe('18:30');
    expect(result.current.weekday('2026-12-04')).toMatch(/пт/i);
    expect(result.current.dayMonth('2026-12-04')).toMatch(/4\s+дек/);
    expect(result.current.monthYear('2026-03')).toMatch(/мар.*26/);
    expect(result.current.dateLong('2026-12-04T12:00:00Z')).toContain('декабря');
  });

  it('размер и промежуток читаются человеком: старшие единицы, без лишнего', async () => {
    const i = await createI18n(commonResources);
    const wrapper = ({ children }: { children: ReactNode }) => createElement(I18nextProvider, { i18n: i }, children);
    const { result } = renderHook(() => useFormat(), { wrapper });
    const { bytes, span } = result.current;
    expect(bytes(0)).toMatch(/^0\s?б/i);
    expect(bytes(1536)).toMatch(/^1,5\s?кб/i);
    expect(bytes(5 * 1024 * 1024)).toMatch(/^5\s?мб/i);
    expect(span(45)).toMatch(/^45\s?с/);
    expect(span(125)).toMatch(/^2\s?м.*5\s?с/);
    expect(span(3 * 86400 + 4 * 3600 + 59)).toMatch(/^3\s?д.*4\s?ч/);
    expect(span(0)).toMatch(/^0\s?с/);
  });
});
