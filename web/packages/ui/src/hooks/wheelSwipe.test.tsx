import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Sheet, useSheetExpand } from '../primitives/Sheet';
import { Tabs, TabsList, TabsPages, TabsTrigger } from '../primitives/Tabs';

const change = vi.fn();
let clock = 0;
const pause = (ms: number) => { clock += ms; vi.advanceTimersByTime(ms); };
beforeEach(() => { vi.useFakeTimers(); pause(500); change.mockReset(); });
afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks(); });

/** Поток событий тачпада: по одному в 16 мс. Возвращает, сколько из них забрали себе. */
function wheel(el: Element, deltas: number[], extra: WheelEventInit = {}) {
  let taken = 0;
  for (const deltaX of deltas) {
    clock += 16;
    vi.advanceTimersByTime(16);
    const event = new WheelEvent('wheel', { bubbles: true, cancelable: true, deltaX, ...extra });
    Object.defineProperty(event, 'timeStamp', { value: clock });
    fireEvent(el, event);
    if (event.defaultPrevented) taken += 1;
  }
  return taken;
}
/** Свайп с инерцией: разгон, пик и затухание почти на секунду. */
const swipe = [4, 18, 45, 80, 110, ...Array.from({ length: 50 }, (_, i) => 110 * 0.93 ** (i + 1))];

const tabs = (value = 'б') => (
    <Tabs value={value} onValueChange={() => {}}>
      <TabsList>{['а', 'б', 'в'].map((v) => <TabsTrigger key={v} value={v}>{v}</TabsTrigger>)}</TabsList>
      <TabsPages values={['а', 'б', 'в']} value={value} onValueChange={change}>
        страница<div data-testid="own" style={{ overflowX: 'auto' }}>карусель</div>
      </TabsPages>
    </Tabs>
);
function show(value?: string) {
  render(tabs(value));
  return screen.getByRole('tabpanel');
}

it('один свайп с инерцией листает один раз, в обе стороны и над самим рядом вкладок', () => {
  const page = show();
  expect(wheel(page, swipe)).toBe(swipe.length);
  expect(change.mock.calls).toEqual([['в']]);
  pause(200);
  wheel(screen.getByRole('tablist'), swipe.map((x) => -x));
  expect(change.mock.calls).toEqual([['в'], ['а']]);
});

it('второй свайп поверх инерции первого тоже считается', () => {
  const page = show();
  wheel(page, swipe.slice(0, 35));
  wheel(page, swipe);
  expect(change).toHaveBeenCalledTimes(2);
});

it('чуть сдвинули и убрали пальцы — страница возвращается', () => {
  const page = show();
  wheel(page, [10, 20, 15]);
  expect(page.style.transform).toMatch(/translateX\(-\d/);
  pause(200);
  expect(page.style.transform).toBe('');
  expect(change).not.toHaveBeenCalled();
});

it('прокрутку вниз, масштаб, край без продолжения и чужую прокрутку вбок не забирает', () => {
  const page = show('в');
  expect(wheel(page, swipe, { deltaY: 300 })).toBe(0);
  expect(wheel(page, swipe, { ctrlKey: true })).toBe(0);
  expect(wheel(page, swipe)).toBe(0);
  const own = screen.getByTestId('own');
  vi.spyOn(own, 'scrollWidth', 'get').mockReturnValue(900);
  vi.spyOn(own, 'clientWidth', 'get').mockReturnValue(300);
  expect(wheel(own, swipe.map((x) => -x))).toBe(0);
  expect(change).not.toHaveBeenCalled();
});

describe('шторка', () => {
  const left = swipe;
  const right = swipe.map((x) => -x);

  it('закрывается свайпом вправо из любого места; остаток инерции не листает вкладки под ней', () => {
    const close = vi.fn();
    const page = (open: boolean) => <>{tabs()}<Sheet open={open} title="Карточка" closeLabel="Закрыть" onOpenChange={close}>тело</Sheet></>;
    const { rerender } = render(page(true));
    wheel(document.body, left);
    expect(close).not.toHaveBeenCalled();
    pause(200);
    wheel(document.body, right.slice(0, 8));
    expect(close).toHaveBeenCalledExactlyOnceWith(false);
    rerender(page(false));
    wheel(screen.getByRole('tabpanel'), right.slice(8));
    expect(change).not.toHaveBeenCalled();
    pause(200);
    wheel(screen.getByRole('tabpanel'), right);
    expect(change).toHaveBeenCalledExactlyOnceWith('а');
  });

  it('вкладки внутри шторки листаются первыми, а с крайней тот же жест закрывает её', () => {
    const close = vi.fn();
    const sheet = (value: string) => <Sheet open title="Карточка" closeLabel="Закрыть" onOpenChange={close}>{tabs(value)}</Sheet>;
    const { rerender } = render(sheet('б'));
    wheel(screen.getByRole('tabpanel'), right);
    expect(change).toHaveBeenCalledExactlyOnceWith('а');
    expect(close).not.toHaveBeenCalled();
    rerender(sheet('а'));
    pause(200);
    wheel(screen.getByRole('tabpanel'), right);
    expect(close).toHaveBeenCalledExactlyOnceWith(false);
  });

  it('свайпом справа налево раскрывается, если содержимое это умеет', () => {
    const [close, prepare, go] = [vi.fn(), vi.fn(), vi.fn()];
    function Card() { useSheetExpand({ prepare, go }); return <>карточка</>; }
    const { rerender } = render(<Sheet open title="Карточка" closeLabel="Закрыть" onOpenChange={close}><Card /></Sheet>);
    const dialog = screen.getByRole('dialog');
    expect(dialog).toHaveAttribute('data-expandable');
    wheel(document.body, [30, 20]);
    expect(prepare).toHaveBeenCalledTimes(1);
    expect(dialog.style.transform).toBe('translateX(-25px)');
    pause(200);
    expect(dialog.style.transform).toBe('');
    expect(go).not.toHaveBeenCalled();
    wheel(document.body, left);
    expect(go).toHaveBeenCalledTimes(1);
    expect(close).not.toHaveBeenCalled();
    rerender(<Sheet open title="Карточка" closeLabel="Закрыть" onOpenChange={close}>другое</Sheet>);
    expect(dialog).not.toHaveAttribute('data-expandable');
    pause(400);
    wheel(document.body, left);
    expect(go).toHaveBeenCalledTimes(1);
  });

  it('из двух открытых отзывается верхняя, окно popup не закрывается', () => {
    const [lower, upper] = [vi.fn(), vi.fn()];
    const { unmount } = render(<><Sheet open title="Нижняя" closeLabel="Закрыть" onOpenChange={lower}>а</Sheet><Sheet open title="Верхняя" closeLabel="Закрыть" onOpenChange={upper}>б</Sheet></>);
    wheel(document.body, right);
    expect([lower.mock.calls.length, upper.mock.calls.length]).toEqual([0, 1]);
    unmount();
    pause(200);
    render(<Sheet open variant="popup" title="Окно" closeLabel="Закрыть" onOpenChange={lower}>в</Sheet>);
    wheel(document.body, right);
    expect(lower).not.toHaveBeenCalled();
  });
});
