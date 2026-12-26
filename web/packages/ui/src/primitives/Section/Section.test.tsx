import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Section, SectionHead } from './Section';

describe('Section', () => {
  it('раздел с заголовком третьего уровня, подписью и содержимым', () => {
    render(<Section title="Лента паблика" aside="новости">тело</Section>);
    expect(screen.getByRole('heading', { level: 3, name: 'Лента паблика' })).toBeInTheDocument();
    expect(screen.getByText('новости')).toBeInTheDocument();
    expect(screen.getByText('тело')).toBeInTheDocument();
  });

  it('строка заголовка без раздела — для рядов со своими кнопками', () => {
    const { container } = render(<SectionHead plain title="Сейчас смотрю" aside="скрыто" />);
    expect(screen.getByRole('heading', { level: 3, name: 'Сейчас смотрю' })).toBeInTheDocument();
    expect(container.querySelector('section')).toBeNull();
  });
});
