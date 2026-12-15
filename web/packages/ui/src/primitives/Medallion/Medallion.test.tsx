import { render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { Medallion } from './Medallion';

it('добавляет знак вопроса только для скрытой иллюстрации', () => {
  const props = { tone: 'rare', label: 'Редкая', artwork: 'YWJj' } as const;
  const { rerender } = render(<Medallion {...props} mystery />);
  expect(screen.getByText('?')).toBeInTheDocument();
  rerender(<Medallion {...props} />);
  expect(screen.queryByText('?')).toBeNull();
  expect(screen.getByText('Редкая')).toBeInTheDocument();
});

it('в компактном виде подпись остаётся для скринридера, но не занимает места', () => {
  render(<Medallion tone="epic" label="Эпическая" artwork="YWJj" compact />);
  expect(screen.getByText('Эпическая').parentElement).toHaveAttribute('data-compact', 'true');
});

it('при анимации повторно использует тот же ресурс и заменяет центральный слой у секрета', () => {
  const props = { tone: 'epic', label: 'Эпическая', artwork: 'YWJj', motion: 'reveal' } as const;
  const { rerender } = render(<Medallion {...props} />);
  const layers = screen.getAllByRole('presentation', { hidden: true });
  expect(layers).toHaveLength(2);
  expect(layers[1]).toHaveAttribute('src', layers[0]!.getAttribute('src'));
  rerender(<Medallion {...props} mystery />);
  expect(screen.getAllByRole('presentation', { hidden: true })).toHaveLength(1);
});

it('перелёт совмещает центры знаков, при закрытии возвращает знак и восстанавливает источник', () => {
  const media = vi.spyOn(window, 'matchMedia').mockReturnValue(window.matchMedia('all'));
  const hide = { cancel: vi.fn() };
  const origin = { current: document.createElement('span') };
  origin.current.animate = vi.fn().mockReturnValue(hide);
  origin.current.getBoundingClientRect = () => new DOMRect(10, 20, 100, 100);
  const fly = vi.fn().mockReturnValue({ cancel: vi.fn() });
  const bounds = vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue(new DOMRect(200, 300, 200, 200));
  const original = HTMLElement.prototype.animate;
  HTMLElement.prototype.animate = fly;
  try {
    const props = { tone: 'rare', label: 'Редкая', artwork: 'YWJj', motion: 'reveal', origin } as const;
    const { rerender, unmount } = render(<Medallion {...props} />);
    const start = 'translate(-240px, -330px) scale(0.5)';
    expect(fly.mock.calls[0]?.[0].transform).toEqual([start, 'none']);
    rerender(<Medallion {...props} returning />);
    expect(fly.mock.calls[1]?.[0].transform[1]).toBe(start);
    unmount();
    expect(hide.cancel).toHaveBeenCalled();
  } finally {
    bounds.mockRestore();
    media.mockRestore();
    HTMLElement.prototype.animate = original;
  }
});

it('картинка по ссылке (загруженная иконка) вытесняет встроенную, без ссылки рисуется встроенная', () => {
  const props = { tone: 'epic', label: 'Эпическая', artwork: 'YWJj', motion: 'preview' } as const;
  const { container, rerender } = render(<Medallion {...props} artworkUrl="/api/v1/achievements/art/x/epic?size=256" />);
  const srcs = () => [...container.querySelectorAll('img')].map((i) => i.getAttribute('src'));
  expect(srcs()).toEqual(['/api/v1/achievements/art/x/epic?size=256', '/api/v1/achievements/art/x/epic?size=256']);
  rerender(<Medallion {...props} />);
  expect(srcs()).toEqual(['data:image/svg+xml;base64,YWJj', 'data:image/svg+xml;base64,YWJj']);
});
