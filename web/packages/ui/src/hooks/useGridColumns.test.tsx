import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useGridColumns } from './useGridColumns';

function Grid() {
  const [columns, ref] = useGridColumns();
  return <div ref={ref} data-testid="grid">{columns}</div>;
}

afterEach(() => vi.restoreAllMocks());

describe('useGridColumns', () => {
  it('считает дорожки вычисленной сетки', () => {
    vi.spyOn(window, 'getComputedStyle').mockReturnValue({ gridTemplateColumns: '180px 180px 180px 180px' } as CSSStyleDeclaration);
    render(<Grid />);
    expect(screen.getByTestId('grid')).toHaveTextContent('4');
  });

  it('без сетки (например, `none`) — одна колонка', () => {
    vi.spyOn(window, 'getComputedStyle').mockReturnValue({ gridTemplateColumns: 'none' } as CSSStyleDeclaration);
    render(<Grid />);
    expect(screen.getByTestId('grid')).toHaveTextContent('1');
  });
});
