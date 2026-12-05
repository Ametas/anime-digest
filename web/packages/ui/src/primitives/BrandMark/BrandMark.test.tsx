import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { BrandMark } from './BrandMark';

describe('BrandMark', () => {
  it('знак по умолчанию — span с буквой', () => {
    render(<BrandMark>A</BrandMark>);
    expect(screen.getByText('A').tagName).toBe('SPAN');
  });

  it('asChild отдаёт оформление ссылке и не добавляет обёртку', () => {
    render(<BrandMark asChild><a href="/pro" aria-label="Pro">A</a></BrandMark>);
    expect(screen.getByRole('link', { name: 'Pro' })).toHaveTextContent('A');
  });
});
