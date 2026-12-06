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

/** Кадры идут сразу и «через секунду»: прокрутка доходит до цели за один шаг. */
const instantFrames = () => vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => { cb(performance.now() + 10_000); return 1; });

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
    instantFrames();
    const scrollTo = vi.spyOn(window, 'scrollTo');
    vi.spyOn(window, 'innerHeight', 'get').mockReturnValue(800);
    setScroll(100);
    const { result } = renderHook(() => useFranchisePanel());
    act(() => result.current.toggle(5));
    act(() => result.current.panelRef(layout(700, 1200)));
    act(() => result.current.onOpened());
    // блок кончается на 1200 при окне 800 и поле 24: нужно прокрутить на 424
    expect(scrollTo).toHaveBeenCalledWith(expect.objectContaining({ top: 524 }));
    setScroll(524);
    await act(async () => result.current.toggle(5));
    expect(scrollTo).toHaveBeenCalledWith(expect.objectContaining({ top: 100 }));
    expect(result.current.open).toBe(false);
  });

  it('если окно двигали вручную, при закрытии его не возвращают', async () => {
    instantFrames();
    const scrollTo = vi.spyOn(window, 'scrollTo');
    vi.spyOn(window, 'innerHeight', 'get').mockReturnValue(800);
    setScroll(100);
    const { result } = renderHook(() => useFranchisePanel());
    act(() => result.current.toggle(5));
    act(() => result.current.panelRef(layout(700, 1200)));
    act(() => result.current.onOpened());
    setScroll(1500);
    scrollTo.mockClear();
    await act(async () => result.current.toggle(5));
    expect(scrollTo).not.toHaveBeenCalled();
    expect(result.current.open).toBe(false);
  });

  it('ряд и блок не помещаются в окно — ряд выравнивается к верху', () => {
    instantFrames();
    const scrollTo = vi.spyOn(window, 'scrollTo');
    vi.spyOn(window, 'innerHeight', 'get').mockReturnValue(800);
    const { result } = renderHook(() => useFranchisePanel());
    act(() => result.current.toggle(5));
    act(() => result.current.panelRef(layout(500, 1700)));
    act(() => result.current.onOpened());
    expect(scrollTo).toHaveBeenCalledWith(expect.objectContaining({ top: 476 }));
  });

  it('прокрутка стартует в начале раскрытия и целится в конечную высоту блока, а не в текущую', () => {
    instantFrames();
    const scrollTo = vi.spyOn(window, 'scrollTo');
    vi.spyOn(window, 'innerHeight', 'get').mockReturnValue(800);
    const { result } = renderHook(() => useFranchisePanel());
    act(() => result.current.toggle(5));
    // блок свёрнут (низ 700), а содержимое выше на 500: после раскрытия низ будет на 1200
    const panel = layout(600, 700);
    const reveal = document.createElement('div');
    const inner = document.createElement('div');
    reveal.append(inner);
    panel.append(reveal);
    reveal.getBoundingClientRect = () => ({ height: 0 }) as DOMRect;
    Object.defineProperty(inner, 'scrollHeight', { value: 500 });
    act(() => result.current.panelRef(panel));
    act(() => result.current.onOpening());
    expect(scrollTo).toHaveBeenCalledWith(expect.objectContaining({ top: 424 }));
  });
});
