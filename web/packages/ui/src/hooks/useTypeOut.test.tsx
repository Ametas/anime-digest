import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useTypeOut } from './useTypeOut';

function motion(reduced: boolean) {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: reduced, media: query, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {}, dispatchEvent: () => false }));
}
const wait = (ms: number) => act(async () => { await vi.advanceTimersByTimeAsync(ms); });

beforeEach(() => { vi.useFakeTimers(); motion(false); });
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); vi.restoreAllMocks(); });

describe('useTypeOut', () => {
  it('печатает целыми словами и доходит до конца', async () => {
    const text = 'Ну здравствуй. Рассказывай.\n\nЯ слушаю.';
    const { result } = renderHook(() => useTypeOut(text, { by: 'word' }));
    expect(result.current).toMatchObject({ shown: '', typing: true });
    await wait(40);
    expect(result.current.shown).toBe('Ну');
    await wait(40);
    expect(result.current.shown).toBe('Ну здравствуй.');
    // после конца фразы — пауза
    await wait(40);
    expect(result.current.shown).toBe('Ну здравствуй.');
    await wait(3000);
    expect(result.current).toMatchObject({ shown: text, typing: false });
  });

  it('длинный текст укладывается в предел, `finish` показывает всё сразу', async () => {
    const text = 'слово '.repeat(2000).trim();
    const { result } = renderHook(() => useTypeOut(text, { by: 'word', limit: 2000 }));
    await wait(1000);
    expect(result.current.typing).toBe(true);
    await wait(1500);
    expect(result.current.typing).toBe(false);
    const short = renderHook(() => useTypeOut('Раз два три', { by: 'word' }));
    act(() => short.result.current.finish());
    expect(short.result.current).toMatchObject({ shown: 'Раз два три', typing: false });
  });

  it('новый текст начинается сначала, скрытая вкладка и «уменьшить движение» — сразу целиком', async () => {
    const { result, rerender } = renderHook(({ text }) => useTypeOut(text), { initialProps: { text: 'Первый' } });
    await wait(200);
    expect(result.current.shown).toBe('Первый');
    rerender({ text: 'Второй' });
    expect(result.current.shown).toBe('');
    vi.spyOn(document, 'hidden', 'get').mockReturnValue(true);
    act(() => { document.dispatchEvent(new Event('visibilitychange')); });
    expect(result.current.shown).toBe('Второй');
    motion(true);
    expect(renderHook(() => useTypeOut('Третий')).result.current.shown).toBe('Третий');
  });
});
