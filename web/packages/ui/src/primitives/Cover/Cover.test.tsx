import { fireEvent, render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Cover } from './Cover';

describe('Cover', () => {
  it('без постера рисует обложку с названием и знаком', () => {
    const { container, getByText } = render(<Cover glyph="Ф" seed={3} meta="ТВ · 2023" title="Фрирен" />);
    expect(container.querySelector('img')).toBeNull();
    expect(getByText('Фрирен')).toBeInTheDocument();
    expect(getByText('Ф')).toHaveAttribute('aria-hidden', 'true');
  });

  it('с постером показывает картинку без реферера', () => {
    const { container } = render(<Cover src="https://img.example/p.jpg" glyph="Ф" seed={1} title="Фрирен" />);
    const img = container.querySelector('img');
    expect(img).toHaveAttribute('src', 'https://img.example/p.jpg');
    expect(img).toHaveAttribute('referrerpolicy', 'no-referrer');
  });

  it('постер не загрузился (хост не разрешён CSP) — возвращается нарисованная обложка', () => {
    const { container, getByText } = render(<Cover src="https://img.example/p.jpg" glyph="Ф" seed={1} title="Фрирен" />);
    fireEvent.error(container.querySelector('img')!);
    expect(container.querySelector('img')).toBeNull();
    expect(getByText('Фрирен')).toBeInTheDocument();
  });

  it('палитра зависит только от seed', () => {
    const a = render(<Cover glyph="a" seed={7} />).container.firstElementChild?.className;
    const b = render(<Cover glyph="b" seed={7} />).container.firstElementChild?.className;
    expect(a).toBe(b);
  });
});
