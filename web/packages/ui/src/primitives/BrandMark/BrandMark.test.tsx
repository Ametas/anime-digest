import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { BrandMark } from './BrandMark';

describe('BrandMark', () => {
  it('звезда рисуется сама, дети — украшения поверх неё', () => {
    const { container } = render(<BrandMark><i>колпак</i></BrandMark>);
    const mark = container.firstElementChild;
    expect(mark?.tagName).toBe('SPAN');
    expect(mark?.querySelectorAll('svg[aria-hidden="true"]')).toHaveLength(1);
    expect(mark).toHaveTextContent('колпак');
  });

  it('asChild отдаёт оформление ссылке и не добавляет обёртку', () => {
    render(<BrandMark asChild><a href="/pro" aria-label="Pro"><i>корона</i></a></BrandMark>);
    const link = screen.getByRole('link', { name: 'Pro' });
    expect(link.querySelector('svg')).not.toBeNull();
    expect(link).toHaveTextContent('корона');
    expect(link.parentElement?.querySelector('span')).toBeNull();
  });
});
