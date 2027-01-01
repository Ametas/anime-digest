import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Sheet } from './Sheet';

describe('Sheet', () => {
  it('диалог с заголовком; закрывается кнопкой и Esc', async () => {
    const onOpenChange = vi.fn();
    render(<Sheet open onOpenChange={onOpenChange} title="Карточка" closeLabel="Закрыть">тело</Sheet>);
    expect(screen.getByRole('dialog', { name: 'Карточка' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Закрыть' }));
    expect(onOpenChange).toHaveBeenCalledWith(false);
    onOpenChange.mockClear();
    await userEvent.keyboard('{Escape}');
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it('окно по центру: шапка с кнопками, низ на месте', async () => {
    const onOpenChange = vi.fn();
    render(<Sheet open onOpenChange={onOpenChange} title="Окно" closeLabel="Закрыть" variant="center" actions={<button>РУ</button>} footer="низ">тело</Sheet>);
    expect(screen.getByRole('heading', { name: 'Окно' })).toBeVisible();
    expect(screen.getByText('низ')).toBeInTheDocument();
    await userEvent.tab();
    expect(screen.getByRole('button', { name: 'Закрыть' })).toHaveFocus();
    await userEvent.click(screen.getByRole('button', { name: 'РУ' }));
    expect(onOpenChange).not.toHaveBeenCalled();
  });

  it('закрытая шторка ничего не рисует', () => {
    render(<Sheet open={false} onOpenChange={() => {}} title="Карточка" closeLabel="Закрыть">тело</Sheet>);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it.each(['hero', 'popup'] as const)('вариант %s: без шапки, заголовок остаётся для скринридера, закрытие — плавающей кнопкой', async (variant) => {
    const onOpenChange = vi.fn();
    render(<Sheet open onOpenChange={onOpenChange} title="Данданн" closeLabel="Закрыть" variant={variant}><p>обложка</p></Sheet>);
    expect(screen.getByRole('dialog', { name: 'Данданн' })).toBeInTheDocument();
    expect(screen.getAllByRole('heading')).toHaveLength(1);
    expect(screen.getByText('обложка')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Закрыть' }));
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it.each(['plain', 'hero'] as const)('вариант %s: стрелка «назад» есть, только когда есть куда вернуться, и шторку не закрывает', async (variant) => {
    const props = { open: true, onOpenChange: vi.fn(), title: 'Манга', closeLabel: 'Закрыть', backLabel: 'Назад', variant };
    const onBack = vi.fn();
    const { rerender } = render(<Sheet {...props}>тело</Sheet>);
    expect(screen.queryByRole('button', { name: 'Назад' })).toBeNull();
    rerender(<Sheet {...props} onBack={onBack}>тело</Sheet>);
    await userEvent.click(screen.getByRole('button', { name: 'Назад' }));
    expect(onBack).toHaveBeenCalledOnce();
    expect(props.onOpenChange).not.toHaveBeenCalled();
  });

  it('при смене размера окна сохраняет содержимое диалога', () => {
    const props = { open: true, onOpenChange: vi.fn(), title: 'Плеер', closeLabel: 'Закрыть' };
    const { rerender } = render(<Sheet {...props} variant="popup" size="cinema">Видео</Sheet>);
    const dialog = screen.getByRole('dialog');
    expect(dialog.className).toMatch(/cinema/);
    rerender(<Sheet {...props} variant="popup" size="viewport">Видео</Sheet>);
    expect(screen.getByRole('dialog')).toBe(dialog);
    expect(dialog.className).toMatch(/viewport/);
  });

  it('size="narrow" узкая шторка: класс ширины ставится только по просьбе', () => {
    const { rerender } = render(<Sheet open onOpenChange={() => {}} title="Настройки" closeLabel="Закрыть" size="narrow">тело</Sheet>);
    expect(screen.getByRole('dialog', { name: 'Настройки' }).className).toMatch(/narrow/);
    rerender(<Sheet open onOpenChange={() => {}} title="Настройки" closeLabel="Закрыть">тело</Sheet>);
    expect(screen.getByRole('dialog', { name: 'Настройки' }).className).not.toMatch(/narrow/);
  });

  it('пока закрывается, показывает то, что было открыто', () => {
    // анимация закрытия идёт: Radix держит шторку до её конца
    const style = vi.spyOn(window, 'getComputedStyle').mockImplementation((el) => ({
      get animationName() { return (el as HTMLElement).dataset.state === 'closed' ? 'leave' : 'enter'; }, display: 'flex', getPropertyValue: () => '',
    }) as unknown as CSSStyleDeclaration);
    const { rerender } = render(<Sheet open onOpenChange={() => {}} title="Данданн" closeLabel="Закрыть">карточка</Sheet>);
    rerender(<Sheet open={false} onOpenChange={() => {}} title="" closeLabel="Закрыть">{null}</Sheet>);
    const dialog = document.querySelector('[role=dialog]')!;
    expect(dialog).toHaveAttribute('data-state', 'closed');
    expect(dialog).toHaveTextContent('Данданнкарточка');
    style.mockRestore();
  });

  it('footer — отдельная полоса под содержимым, без неё ничего лишнего', () => {
    const { rerender } = render(<Sheet open onOpenChange={() => {}} title="Фильтры" closeLabel="Закрыть" footer="Показать">тело</Sheet>);
    expect(screen.getByRole('dialog').querySelector('footer')).toHaveTextContent('Показать');
    rerender(<Sheet open onOpenChange={() => {}} title="Фильтры" closeLabel="Закрыть">тело</Sheet>);
    expect(screen.getByRole('dialog').querySelector('footer')).toBeNull();
  });
});
