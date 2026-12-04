import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Badge } from './Badge';

describe('Badge', () => {
  it('показывает текст, смысл не зависит только от цвета', () => {
    render(<Badge tone="bad">Заблокирован</Badge>);
    expect(screen.getByText('Заблокирован')).toBeInTheDocument();
  });
});
