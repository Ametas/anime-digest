import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Sheet } from '../primitives/Sheet';
import { Tabs, TabsPages } from '../primitives/Tabs';
import { type SwipeOptions, useSwipe } from './useSwipe';

/** Провести пальцем через точки `[x, y, время]`; последняя — отпускание. */
function drag(el: Element, points: [number, number, number][], end: 'pointerup' | 'pointercancel' = 'pointerup', type = 'touch') {
  points.forEach(([clientX, clientY, at], i) => {
    const name = i === 0 ? 'pointerdown' : i === points.length - 1 ? end : 'pointermove';
    const event = new MouseEvent(name, { bubbles: true, clientX, clientY });
    Object.assign(event, { pointerType: type, isPrimary: true, pointerId: 1 });
    Object.defineProperty(event, 'timeStamp', { value: at });
    fireEvent(el, event);
  });
}

beforeEach(() => {
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(390);
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(300);
});
afterEach(() => vi.restoreAllMocks());

describe('useSwipe', () => {
  function Box(props: SwipeOptions) {
    return <div ref={useSwipe(props)} data-testid="box"><input aria-label="поле" /></div>;
  }

  it('дотянули или бросили — срабатывает, чуть сдвинули — возвращается', () => {
    const onSwipe = vi.fn();
    render(<Box direction="right" onSwipe={onSwipe} />);
    const box = screen.getByTestId('box');
    drag(box, [[20, 100, 0], [60, 102, 100], [110, 104, 400], [110, 104, 500]]);
    expect(onSwipe).not.toHaveBeenCalled();
    expect(box.style.transform).toBe('');
    drag(box, [[20, 100, 0], [100, 102, 200], [200, 104, 600], [200, 104, 700]]);
    expect(onSwipe).toHaveBeenCalledTimes(1);
    drag(box, [[20, 100, 0], [40, 100, 10], [80, 100, 30], [80, 100, 31]]);
    expect(onSwipe).toHaveBeenCalledTimes(2);
  });

  it('прокрутку, обратное движение, мышь, поля ввода и прерванный жест не трогает', () => {
    const onSwipe = vi.fn();
    render(<Box direction="right" onSwipe={onSwipe} />);
    const box = screen.getByTestId('box');
    drag(box, [[20, 100, 0], [24, 160, 50], [300, 200, 100], [300, 200, 110]]);
    drag(box, [[300, 100, 0], [200, 100, 50], [350, 100, 100], [350, 100, 110]]);
    drag(box, [[20, 100, 0], [100, 100, 50], [300, 100, 100], [300, 100, 110]], 'pointerup', 'mouse');
    drag(screen.getByLabelText('поле'), [[20, 100, 0], [100, 100, 50], [300, 100, 100], [300, 100, 110]]);
    drag(box, [[20, 100, 0], [100, 100, 50], [300, 100, 100], [300, 100, 110]], 'pointercancel');
    expect(onSwipe).not.toHaveBeenCalled();
    expect(box.style.transform).toBe('');
  });

  it('`eager` срабатывает на ходу, один раз', () => {
    const onSwipe = vi.fn();
    render(<Box direction="up" distance={28} eager onSwipe={onSwipe} />);
    drag(screen.getByTestId('box'), [[50, 300, 0], [50, 280, 50], [50, 240, 100], [50, 200, 150], [50, 200, 160]]);
    expect(onSwipe).toHaveBeenCalledTimes(1);
  });

  it('вверх с сопротивлением: элемент идёт медленнее пальца; `when` запрещает жест', () => {
    const onSwipe = vi.fn();
    const { rerender } = render(<Box direction="up" distance={28} pull={0.5} onSwipe={onSwipe} />);
    const box = screen.getByTestId('box');
    fireEvent(box, Object.assign(new MouseEvent('pointerdown', { bubbles: true, clientX: 50, clientY: 300 }), { pointerType: 'touch', isPrimary: true, pointerId: 1 }));
    fireEvent(box, Object.assign(new MouseEvent('pointermove', { bubbles: true, clientX: 50, clientY: 250 }), { pointerType: 'touch', isPrimary: true, pointerId: 1 }));
    expect(box.style.transform).toBe('translateY(-20px)');
    fireEvent(box, Object.assign(new MouseEvent('pointerup', { bubbles: true, clientX: 50, clientY: 250 }), { pointerType: 'touch', isPrimary: true, pointerId: 1 }));
    expect(onSwipe).toHaveBeenCalledTimes(1);
    rerender(<Box direction="up" distance={28} when={() => false} onSwipe={onSwipe} />);
    drag(box, [[50, 300, 0], [50, 200, 100], [50, 200, 110]]);
    expect(onSwipe).toHaveBeenCalledTimes(1);
  });
});

describe('листание вкладок', () => {
  const left: [number, number, number][] = [[300, 100, 0], [250, 100, 100], [200, 102, 200], [200, 102, 300]];
  const right: [number, number, number][] = [[100, 100, 0], [150, 100, 100], [200, 102, 200], [200, 102, 300]];
  const pages = (value: string, onValueChange: (v: string) => void, onEdge?: (step: 1 | -1) => void, canEdge?: (step: 1 | -1) => boolean) => (
    <Tabs value={value}><TabsPages values={['а', 'б', 'в']} value={value} onValueChange={onValueChange} onEdge={onEdge} canEdge={canEdge}>страница</TabsPages></Tabs>
  );

  it('влево — следующая, вправо — прошлая; за край не листается или уходит в onEdge', () => {
    const [change, edge] = [vi.fn(), vi.fn()];
    const { rerender } = render(pages('б', change));
    drag(screen.getByRole('tabpanel'), left);
    expect(change).toHaveBeenLastCalledWith('в');
    drag(screen.getByRole('tabpanel'), right);
    expect(change).toHaveBeenLastCalledWith('а');
    rerender(pages('в', change));
    drag(screen.getByRole('tabpanel'), left);
    expect(change).toHaveBeenCalledTimes(2);
    rerender(pages('в', change, edge));
    drag(screen.getByRole('tabpanel'), left);
    expect(edge).toHaveBeenCalledExactlyOnceWith(1);
    // за краем ничего нет: жест не начинается, страница не тянется
    rerender(pages('в', change, edge, () => false));
    drag(screen.getByRole('tabpanel'), left.slice(0, -1).concat([[200, 102, 250]]));
    expect(edge).toHaveBeenCalledTimes(1);
    expect(screen.getByRole('tabpanel').style.transform).toBe('');
  });

  it('новая вкладка въезжает со своей стороны, чем бы её ни переключили; при первом показе анимации нет', () => {
    // тестовое окружение просит уменьшить движение: здесь проверяем как раз движение
    vi.stubGlobal('matchMedia', () => ({ matches: false }));
    const animate = vi.fn();
    Object.assign(HTMLElement.prototype, { animate });
    const { rerender } = render(pages('б', () => {}));
    expect(animate).not.toHaveBeenCalled();
    rerender(pages('в', () => {}));
    expect(animate.mock.lastCall![0][0].transform).toBe('translateX(48px)');
    rerender(pages('а', () => {}));
    expect(animate.mock.lastCall![0][0].transform).toBe('translateX(-48px)');
    expect(animate).toHaveBeenCalledTimes(2);
    Reflect.deleteProperty(HTMLElement.prototype, 'animate');
    vi.unstubAllGlobals();
  });

  it('внутри шторки листает вкладки, а с первой вкладки тот же жест закрывает шторку', () => {
    const [change, close] = [vi.fn(), vi.fn()];
    const sheet = (value: string) => <Sheet open title="Неделя" closeLabel="Закрыть" onOpenChange={close}>{pages(value, change)}</Sheet>;
    const { rerender } = render(sheet('б'));
    const far: [number, number, number][] = [[20, 100, 0], [100, 100, 100], [250, 100, 300], [250, 100, 400]];
    drag(screen.getByRole('tabpanel'), far);
    expect(change).toHaveBeenCalledExactlyOnceWith('а');
    expect(close).not.toHaveBeenCalled();
    rerender(sheet('а'));
    drag(screen.getByRole('tabpanel'), far);
    expect(change).toHaveBeenCalledTimes(1);
    expect(close).toHaveBeenCalledExactlyOnceWith(false);
  });
});

describe('жест закрытия шторки', () => {
  const props = { open: true, title: 'Карточка', closeLabel: 'Закрыть' };
  const away: [number, number, number][] = [[20, 100, 0], [100, 100, 100], [250, 100, 300], [250, 100, 400]];

  it('свайп вправо закрывает и сообщает, что жест освоен; подложка светлеет следом', () => {
    const [onOpenChange, onSwipe] = [vi.fn(), vi.fn()];
    render(<Sheet {...props} onOpenChange={onOpenChange} onSwipe={onSwipe} hint="Смахните">тело</Sheet>);
    drag(screen.getByRole('dialog'), away);
    expect(onOpenChange).toHaveBeenCalledExactlyOnceWith(false);
    expect(onSwipe).toHaveBeenCalledTimes(1);
    expect(document.querySelector<HTMLElement>('[data-backdrop]')!.style.opacity).not.toBe('');
  });

  it('закрытие отменили (не сохранено) — шторка возвращается', () => {
    vi.useFakeTimers();
    render(<Sheet {...props} onOpenChange={() => {}}>тело</Sheet>);
    const dialog = screen.getByRole('dialog');
    drag(dialog, away);
    expect(dialog.style.transform).not.toBe('');
    vi.advanceTimersByTime(300);
    expect(dialog.style.transform).toBe('');
    expect(dialog.dataset.swiped).toBeUndefined();
    vi.useRealTimers();
  });

  it('панель dock закрывается вниз, окно popup жестом не закрывается', () => {
    const onOpenChange = vi.fn();
    const { rerender } = render(<Sheet {...props} variant="dock" onOpenChange={onOpenChange}>тело</Sheet>);
    drag(screen.getByRole('dialog'), away);
    expect(onOpenChange).not.toHaveBeenCalled();
    drag(screen.getByRole('dialog'), [[100, 100, 0], [100, 150, 100], [100, 200, 300], [100, 200, 400]]);
    expect(onOpenChange).toHaveBeenCalledTimes(1);
    rerender(<Sheet {...props} variant="popup" onOpenChange={onOpenChange}>тело</Sheet>);
    drag(screen.getByRole('dialog'), away);
    expect(onOpenChange).toHaveBeenCalledTimes(1);
  });
});
