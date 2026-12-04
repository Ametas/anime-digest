import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Panel } from './Panel';

describe('Panel', () => {
  it('секция с заголовком третьего уровня', () => {
    render(<Panel title="Мои лимиты" aside="Free">тело</Panel>);
    expect(screen.getByRole('heading', { level: 3, name: 'Мои лимиты' })).toBeInTheDocument();
    expect(screen.getByText('тело')).toBeInTheDocument();
  });
});
