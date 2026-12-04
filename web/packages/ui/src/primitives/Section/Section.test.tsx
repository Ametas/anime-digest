import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Section } from './Section';

describe('Section', () => {
  it('раздел с заголовком третьего уровня, подписью и содержимым', () => {
    render(<Section title="Лента паблика" aside="новости">тело</Section>);
    expect(screen.getByRole('heading', { level: 3, name: 'Лента паблика' })).toBeInTheDocument();
    expect(screen.getByText('новости')).toBeInTheDocument();
    expect(screen.getByText('тело')).toBeInTheDocument();
  });
});
