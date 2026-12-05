import { act, renderHook } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useFranchisePanel } from './useFranchisePanel';

/** Ряд карточек и блок под ним с заданными прямоугольниками: так хук видит «вёрстку». */
function layout(rowTop: number, panelBottom: number) {
  const ul = document.createElement('ul');
  const row = document.createElement('li');
  const panel = document.createElement('li');
  ul.append(row, panel);
  row.getBoundingClientRect = () => ({ top: rowTop }) as DOMRect;
  panel.getBoundingClientRect = () => ({ bottom: panelBottom }) as DOMRect;
  return panel;
}

const setScroll = (y: number) => Object.defineProperty(window, 'scrollY', { value: y, configurable: true });

afterEach(() => { vi.restoreAllMocks(); setScroll(0); });

describe('useFranchisePanel', () => {
  it('открытие отмечает франшизу, повторное нажатие сворачивает, после анимации блок убирается', async () => {
    const { result } = renderHook(() => useFranchisePanel());
    act(() => result.current.toggle(5));
    expect(result.current).toMatchObject({ selected: 5, shown: 5, open: true });
    await act(async () => result.current.toggle(5));
    expect(result.current).toMatchObject({ selected: null, shown: 5, open: false });
    act(() => result.current.onExited());
    expect(result.current.shown).toBeNull();
  });

  it('после раскрытия сдвигает окно так, чтобы блок был виден; закрытие возвращает его назад', async () => {
    const scrollBy = vi.spyOn(window, 'scrollBy');
    const scrollTo = vi.spyOn(window, 'scrollTo');
    vi.spyOn(window, 'innerHeight', 'get').mockReturnValue(800);
    setScroll(100);
    const { result } = renderHook(() => useFranchisePanel());
    act(() => result.current.toggle(5));
    act(() => result.current.panelRef(layout(700, 1200)));
    act(() => result.current.onOpened());
    // блок кончается на 1200 при окне 800 и поле 24: нужно прокрутить на 424
    expect(scrollBy).toHaveBeenCalledWith(expect.objectContaining({ top: 424 }));
    setScroll(524);
    await act(async () => result.current.toggle(5));
    expect(scrollTo).toHaveBeenCalledWith(expect.objectContaining({ top: 100 }));
    expect(result.current.open).toBe(false);
  });

  it('если окно двигали вручную, при закрытии его не возвращают', async () => {
    const scrollTo = vi.spyOn(window, 'scrollTo');
    vi.spyOn(window, 'innerHeight', 'get').mockReturnValue(800);
    setScroll(100);
    const { result } = renderHook(() => useFranchisePanel());
    act(() => result.current.toggle(5));
    act(() => result.current.panelRef(layout(700, 1200)));
    act(() => result.current.onOpened());
    setScroll(1500);
    await act(async () => result.current.toggle(5));
    expect(scrollTo).not.toHaveBeenCalled();
    expect(result.current.open).toBe(false);
  });

  it('ряд и блок не помещаются в окно — ряд выравнивается к верху', () => {
    const scrollBy = vi.spyOn(window, 'scrollBy');
    vi.spyOn(window, 'innerHeight', 'get').mockReturnValue(800);
    const { result } = renderHook(() => useFranchisePanel());
    act(() => result.current.toggle(5));
    act(() => result.current.panelRef(layout(500, 1700)));
    act(() => result.current.onOpened());
    expect(scrollBy).toHaveBeenCalledWith(expect.objectContaining({ top: 476 }));
  });
});
