import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Skeleton } from './Skeleton';

describe('Skeleton', () => {
  it('скрыт от скринридера и принимает размеры', () => {
    const { container } = render(<Skeleton width="60%" height="10px" />);
    const el = container.firstElementChild as HTMLElement;
    expect(el).toHaveAttribute('aria-hidden', 'true');
    expect(el.style.getPropertyValue('--sk-w')).toBe('60%');
    expect(el.style.getPropertyValue('--sk-h')).toBe('10px');
  });
});
