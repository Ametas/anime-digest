import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Button } from '../primitives/Button';
import { OverlayButton } from '../primitives/OverlayButton';
import { useTapEffects } from './tapEffects';

function Page() {
  useTapEffects();
  return (
    <>
      <Button>Обычная</Button>
      <Button disabled>Нельзя</Button>
      <article data-testid="card"><OverlayButton aria-label="Карточка" /></article>
      <p>текст</p>
    </>
  );
}

const ink = () => document.querySelector<HTMLElement>('[data-tap-ink]');
function touch(el: Element, name: string, x = 10, y = 10, type = 'touch') {
  fireEvent(el, Object.assign(new MouseEvent(name, { bubbles: true, clientX: x, clientY: y }), { pointerType: type, isPrimary: true, pointerId: 1 }));
}

beforeEach(() => {
  vi.useFakeTimers();
  // jsdom раскладку не считает: растянутой кнопке подсказываем карточку, у карточки — размер
  vi.spyOn(HTMLElement.prototype, 'offsetParent', 'get').mockImplementation(function (this: HTMLElement) { return this.parentElement; });
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    return new DOMRect(0, 0, this.dataset.testid === 'card' ? 300 : 80, 40);
  });
});
afterEach(() => { ink()?.remove(); vi.useRealTimers(); vi.restoreAllMocks(); });

describe('волна от касания', () => {
  it('короткое касание показывает волну и убирает её за собой', () => {
    render(<Page />);
    const button = screen.getByRole('button', { name: 'Обычная' });
    touch(button, 'pointerdown');
    expect(ink()).toBeNull();
    touch(button, 'pointerup');
    expect(ink()).toHaveAttribute('aria-hidden', 'true');
    expect(ink()!.style.width).toBe('80px');
    vi.runAllTimers();
    expect(ink()).toBeNull();
  });

  it('растянутая кнопка отвечает всей карточкой', () => {
    render(<Page />);
    const button = screen.getByRole('button', { name: 'Карточка' });
    touch(button, 'pointerdown');
    vi.advanceTimersByTime(100);
    expect(ink()!.style.width).toBe('300px');
  });

  it('прокрутка, мышь, недоступная кнопка и обычный текст волны не вызывают', () => {
    render(<Page />);
    const button = screen.getByRole('button', { name: 'Обычная' });
    touch(button, 'pointerdown');
    touch(button, 'pointermove', 10, 40);
    vi.runAllTimers();
    touch(button, 'pointerdown', 10, 10, 'mouse');
    vi.runAllTimers();
    touch(screen.getByRole('button', { name: 'Нельзя' }), 'pointerdown');
    vi.runAllTimers();
    touch(screen.getByText('текст'), 'pointerdown');
    vi.runAllTimers();
    expect(ink()).toBeNull();
  });
});
