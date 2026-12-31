import { Accordion } from '@anime-hub/ui';
import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { OperationPanel } from './OperationPanel';
import { OperationsPanel } from './OperationsPanel';
import { isFilled, OPERATIONS } from './operations';

afterEach(() => vi.unstubAllGlobals());

const form = (name: string) => screen.getByRole('form', { name });

/** Операции — пункты раскрывающегося списка: форма появляется после нажатия на заголовок. */
const open = (title: string) => userEvent.click(screen.getByRole('button', { name: new RegExp(title) }));

describe('ручные операции каталога', () => {
  it('кнопка закрыта, пока обязательные поля не заполнены и числа не числа', async () => {
    stubApi(() => undefined);
    await renderApp(<OperationsPanel />);
    await open('Закрепить соответствие');
    const submit = screen.getByRole('button', { name: 'Закрепить' });
    expect(submit).toBeDisabled();
    await userEvent.type(screen.getAllByLabelText('ID тайтла каталога')[0]!, 'abc');
    expect(submit).toBeDisabled();
  });

  it('закрепление уходит в API как есть, без подтверждения', async () => {
    const calls = stubApi((c) => (c.path === '/v1/admin/catalog/pins' ? { status: 204 } : undefined));
    await renderApp(<OperationsPanel />);
    await open('Закрепить соответствие');
    const pin = form('Закрепить соответствие');
    await userEvent.type(pin.querySelector('input[inputmode="numeric"]')!, '12');
    const [provider, external] = Array.from(pin.querySelectorAll('input:not([inputmode])')) as HTMLInputElement[];
    await userEvent.type(provider!, 'shikimori');
    await userEvent.type(external!, '999');
    await userEvent.click(screen.getByRole('button', { name: 'Закрепить' }));
    await vi.waitFor(() => expect(calls.some((c) => c.path === '/v1/admin/catalog/pins')).toBe(true));
    expect(calls.find((c) => c.path === '/v1/admin/catalog/pins')?.body).toEqual({ title_id: 12, provider: 'shikimori', external_id: '999', note: null });
  });

  it('опасная операция просит подтверждения, правка полей его сбрасывает', async () => {
    const calls = stubApi((c) => (c.path === '/v1/admin/catalog/franchises/detach' ? { body: { blocked: true, title_id: 5 } } : undefined));
    await renderApp(<OperationsPanel />);
    await open('Вынуть тайтл из франшизы');
    const detach = form('Вынуть тайтл из франшизы');
    const input = detach.querySelector('input')!;
    await userEvent.type(input, '5');
    await userEvent.click(screen.getByRole('button', { name: 'Вынуть' }));
    expect(calls.some((c) => c.method === 'POST')).toBe(false);
    expect(screen.getByRole('button', { name: 'Подтвердите: выполнить' })).toBeInTheDocument();
    await userEvent.type(input, '1');
    expect(screen.queryByRole('button', { name: 'Подтвердите: выполнить' })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Вынуть' }));
    await userEvent.click(screen.getByRole('button', { name: 'Подтвердите: выполнить' }));
    await vi.waitFor(() => expect(calls.find((c) => c.path === '/v1/admin/catalog/franchises/detach')?.body).toEqual({ title_id: 51 }));
  });

  it('очистка источника отправляет повтор кода как confirm', async () => {
    const calls = stubApi((c) => (c.path === '/v1/admin/catalog/providers/mal/purge' ? { body: { rebuilt_titles: 3 } } : undefined));
    // код известен из карточки источника: вводят только его повтор
    await renderApp(<Accordion type="single" collapsible><OperationPanel op={OPERATIONS.find((o) => o.key === 'purge')!} preset={{ code: 'mal' }} /></Accordion>);
    await open('Очистить источник');
    const fields = form('Очистить источник').querySelectorAll('input');
    expect(fields).toHaveLength(1);
    await userEvent.type(fields[0]!, 'mal');
    await userEvent.click(screen.getByRole('button', { name: 'Очистить' }));
    await userEvent.click(screen.getByRole('button', { name: 'Подтвердите: выполнить' }));
    await vi.waitFor(() => expect(calls.find((c) => c.path === '/v1/admin/catalog/providers/mal/purge')?.body).toEqual({ confirm: 'mal' }));
  });

  it('ошибка API показывается в уведомлении, поля остаются', async () => {
    stubApi(() => ({ status: 404, body: { title: 'not found', detail: 'нет такого тайтла', code: 'not_found' } }));
    await renderApp(<OperationsPanel />);
    await open('Снять запрет привязки к франшизам');
    const allow = form('Снять запрет привязки к франшизам');
    await userEvent.type(allow.querySelector('input')!, '7');
    await userEvent.click(screen.getByRole('button', { name: 'Снять запрет' }));
    expect(await screen.findByText('Не удалось выполнить операцию: нет такого тайтла')).toBeInTheDocument();
    expect(allow.querySelector('input')).toHaveValue('7');
  });

  it('пункты раскрываются по одному: открытие другого закрывает прежний', async () => {
    stubApi(() => undefined);
    await renderApp(<OperationsPanel />);
    await open('Закрепить соответствие');
    expect(screen.getByRole('form', { name: 'Закрепить соответствие' })).toBeInTheDocument();
    await open('Вынуть тайтл из франшизы');
    expect(screen.queryByRole('form', { name: 'Закрепить соответствие' })).toBeNull();
    expect(screen.getByRole('form', { name: 'Вынуть тайтл из франшизы' })).toBeInTheDocument();
    // необратимая очистка лежит в карточке источника, а не среди правок связей
    expect(screen.queryByRole('button', { name: /Очистить источник/ })).toBeNull();
  });

  it('isFilled: необязательное поле можно оставить пустым', () => {
    const pin = OPERATIONS.find((o) => o.key === 'pin')!;
    expect(isFilled(pin, { title_id: '1', provider: 'a', external_id: 'b' })).toBe(true);
    expect(isFilled(pin, { title_id: '0', provider: 'a', external_id: 'b' })).toBe(false);
  });
});
