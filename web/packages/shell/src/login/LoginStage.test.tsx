import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { LoginStage } from './LoginStage';

afterEach(() => document.documentElement.removeAttribute('data-enter'));

describe('LoginStage', () => {
  it('название — заголовок страницы, акцентная точка в имя не входит; пояснение, метки и карточка на месте', () => {
    render(
      <LoginStage title="Neksa" lead="Дневник и расписание" chips={['Дневник', 'Друзья']}>
        <p>карточка входа</p>
      </LoginStage>,
    );
    expect(screen.getByRole('heading', { level: 1, name: 'Neksa' })).toBeTruthy();
    expect(screen.getByText('Дневник и расписание')).toBeTruthy();
    expect(screen.getByText('Друзья')).toBeTruthy();
    expect(screen.getByText('карточка входа')).toBeTruthy();
  });

  it('включает анимацию входа; знак и печатающаяся строка скрыты от скринридера', () => {
    const { container } = render(
      <LoginStage title="Neksa" lead="x" typed={{ prefix: 'Здесь:', words: ['дневник'] }}>
        <p>карточка</p>
      </LoginStage>,
    );
    expect(document.documentElement.hasAttribute('data-enter')).toBe(true);
    expect(container.querySelector('span[aria-hidden="true"] > svg')).not.toBeNull();
    const hidden = Array.from(container.querySelectorAll('[aria-hidden="true"]')).map((n) => n.textContent);
    expect(hidden).toContain('Здесь: дневник');
  });
});
