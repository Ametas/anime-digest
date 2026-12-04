import { act, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CountUp } from './CountUp';

afterEach(() => vi.unstubAllGlobals());

function motion(reduced: boolean) {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: reduced, media: query, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {}, dispatchEvent: () => false }));
}

describe('CountUp', () => {
  it('с «уменьшить движение» сразу показывает итог, форматированный вызывающим', () => {
    motion(true);
    render(<p data-testid="n"><CountUp value={1234} format={(n) => n.toLocaleString('ru-RU')} /></p>);
    expect(screen.getByTestId('n').textContent).toBe((1234).toLocaleString('ru-RU'));
  });

  it('иначе стартует с нуля и доходит до значения', async () => {
    motion(false);
    vi.useFakeTimers({ toFake: ['requestAnimationFrame', 'cancelAnimationFrame', 'performance'] });
    render(<p data-testid="n"><CountUp value={100} duration={500} /></p>);
    expect(screen.getByTestId('n').textContent).toBe('0');
    await act(async () => { await vi.advanceTimersByTimeAsync(600); });
    expect(screen.getByTestId('n').textContent).toBe('100');
    vi.useRealTimers();
  });
});
