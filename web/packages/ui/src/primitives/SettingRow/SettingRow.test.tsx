import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { SettingGroup } from './SettingGroup';
import { SettingRow } from './SettingRow';

describe('SettingRow', () => {
  it('название, пояснение и орган управления', () => {
    render(<SettingRow title="По франшизам" hint="Сезоны одной строкой"><button type="button">Включить</button></SettingRow>);
    expect(screen.getByRole('heading', { level: 3, name: 'По франшизам' })).toBeInTheDocument();
    expect(screen.getByText('Сезоны одной строкой')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Включить' })).toBeInTheDocument();
  });

  it('без органа управления правой части нет', () => {
    const { container } = render(<SettingRow title="Тариф" />);
    expect(container.querySelectorAll('section > div')).toHaveLength(1);
  });
});

describe('SettingRow: строка целиком', () => {
  it('открывает: одна кнопка с названием, пояснение читается как описание', async () => {
    const open = vi.fn();
    render(<SettingRow title="Подписки" hint="На новые серии" value="2 из 3" onOpen={open} />);
    const button = screen.getByRole('button', { name: 'Подписки' });
    expect(button).toHaveAccessibleDescription('На новые серии');
    expect(screen.getByText('2 из 3')).toBeInTheDocument();
    await userEvent.click(button);
    expect(open).toHaveBeenCalledOnce();
  });

  it('пока действие идёт, строка не нажимается', () => {
    render(<SettingRow title="Выйти" busy onRun={() => {}} />);
    expect(screen.getByRole('button', { name: 'Выйти' })).toBeDisabled();
  });
});

describe('SettingGroup', () => {
  it('заголовок группы выше заголовков её строк, под карточкой пояснение', () => {
    render(<SettingGroup title="Время" note="По времени Москвы"><SettingRow title="Тихие часы" /></SettingGroup>);
    expect(screen.getByRole('heading', { level: 3, name: 'Время' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { level: 4, name: 'Тихие часы' })).toBeInTheDocument();
    expect(screen.getByText('По времени Москвы')).toBeInTheDocument();
  });

  it('выключенная группа недоступна и для клавиатуры', () => {
    const { container } = render(<SettingGroup disabled><SettingRow title="Тихие часы" /></SettingGroup>);
    expect(container.firstElementChild).toHaveAttribute('inert');
  });
});
