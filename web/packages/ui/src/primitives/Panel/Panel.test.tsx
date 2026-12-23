import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Panel } from './Panel';

describe('Panel', () => {
  it('секция с заголовком третьего уровня', () => {
    render(<Panel title="Мои лимиты" aside="Free">тело</Panel>);
    expect(screen.getByRole('heading', { level: 3, name: 'Мои лимиты' })).toBeInTheDocument();
    expect(screen.getByText('тело')).toBeInTheDocument();
  });

  it('flow складывает содержимое в один столбец-контейнер, без него дети идут прямо в секции', () => {
    const { container, rerender } = render(<Panel title="П" flow><p>а</p><p>б</p></Panel>);
    const section = container.querySelector('section')!;
    const body = screen.getByText('а').parentElement!;
    expect(body.parentElement).toBe(section);
    expect(body.children).toHaveLength(2);
    rerender(<Panel title="П"><p>а</p></Panel>);
    expect(screen.getByText('а').parentElement).toBe(container.querySelector('section'));
  });
});

it('стекло — только у обычной панели: у цветных своя заливка', () => {
  const { rerender } = render(<Panel title="Панель">текст</Panel>);
  const panel = () => screen.getByText('Панель').closest('section');
  expect(panel()).toHaveAttribute('data-glass');
  rerender(<Panel title="Панель" tone="fill">текст</Panel>);
  expect(panel()).not.toHaveAttribute('data-glass');
});
