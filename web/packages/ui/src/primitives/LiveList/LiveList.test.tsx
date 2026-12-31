import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { LiveList, mergeOrder } from './LiveList';

afterEach(() => vi.restoreAllMocks());
const list = (...keys: string[]) => keys.map((key) => ({ key, node: <span>{key}</span> }));

describe('LiveList', () => {
  it('уходящий пункт остаётся после своего соседа', () => {
    expect(mergeOrder(['a', 'b', 'c'], ['a', 'c'])).toEqual(['a', 'b', 'c']);
    expect(mergeOrder(['a', 'b', 'c'], ['c'])).toEqual(['a', 'b', 'c']);
    expect(mergeOrder(['a', 'b'], ['n', 'a'])).toEqual(['n', 'a', 'b']);
    expect(mergeOrder([], ['a'])).toEqual(['a']);
  });

  it('без анимации список сразу равен данным', () => {
    const { rerender } = render(<LiveList items={list('a', 'b')} />);
    rerender(<LiveList items={list('b', 'c')} />);
    expect(screen.getAllByRole('listitem').map((x) => x.textContent)).toEqual(['b', 'c']);
  });

  it('с анимацией ушедший пункт сворачивается с прежним содержимым и недоступен, потом исчезает', () => {
    vi.spyOn(window, 'matchMedia').mockReturnValue({ matches: false } as MediaQueryList);
    const { rerender } = render(<LiveList items={list('a', 'b')} />);
    act(() => rerender(<LiveList items={list('b')} />));
    const leaving = screen.getByText('a').closest('li')!;
    expect(leaving).toHaveAttribute('inert');
    fireEvent.transitionEnd(leaving.firstElementChild!, { propertyName: 'grid-template-rows' });
    expect(screen.queryByText('a')).toBeNull();
    expect(screen.getByText('b')).toBeInTheDocument();
  });
});
