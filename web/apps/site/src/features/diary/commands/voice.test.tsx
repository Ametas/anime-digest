import { screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { selectMode } from '../../speech/preference';
import { device, removeDevice } from '../../speech/fakeMicrophone';
import * as engine from '../../speech/localEngine';
import { background, button, open, preview, reply } from './testing';

let mic: ReturnType<typeof device>;
beforeEach(() => { mic = device(); });
afterEach(() => { vi.restoreAllMocks(); vi.unstubAllGlobals(); localStorage.removeItem('neksa.speech.mode'); removeDevice(); });

type User = Awaited<ReturnType<typeof open>>['user'];
const record = async (user: User) => {
  await user.click(await button('Сказать команду'));
  await user.click(await button('Остановить и распознать'));
};

describe('голос в окне команд', () => {
  it('сервер: услышанное один раз уходит в разбор без нажатия, дневник не меняется', async () => {
    const { user, previews, writes, heard } = await open([preview()], { hear: () => reply(200, { text: 'ещё две серии' }) });
    expect(mic.getUserMedia).not.toHaveBeenCalled();
    await record(user);
    expect(await button('Записать 1 тайтл')).toBeEnabled();
    expect(heard).toEqual(['?lang=ru']);
    expect(previews()).toEqual([{ lang: 'ru', text: 'ещё две серии' }]);
    expect(writes()).toHaveLength(0);
    expect(mic.track.stop).toHaveBeenCalled();
  });

  it.each([
    ['отмена', async (user: User) => { await user.click(await button('Отмена')); }],
    ['закрытие', async (user: User) => { await user.keyboard('{Escape}'); }],
    ['уход в фон', () => background(true)],
  ])('%s до ответа распознавания: разбора нет', async (_, leave) => {
    let finish: (response: Response) => void = () => {};
    const { user, previews } = await open([preview()], { hear: () => new Promise<Response>((resolve) => { finish = resolve; }) });
    await record(user);
    await leave(user);
    finish(reply(200, { text: 'ещё две серии' }));
    await new Promise((done) => { setTimeout(done, 30); });
    expect(previews()).toHaveLength(0);
  });

  it('тишина: повтор предложен, разбора нет', async () => {
    const { user, previews } = await open([], { hear: () => reply(200, { text: ' ' }) });
    await record(user);
    expect(await screen.findByRole('alert')).toHaveTextContent('Речь не распознана');
    expect(await button('Сказать команду')).toBeEnabled();
    expect(previews()).toHaveLength(0);
  });

  it('разбор не ответил: услышанное остаётся в поле', async () => {
    const { user } = await open([reply(503, {})], { hear: () => reply(200, { text: 'ещё две серии' }) });
    await record(user);
    expect(await screen.findByDisplayValue('ещё две серии')).toBeInTheDocument();
    expect(await button('Разобрать')).toBeEnabled();
  });

  it('отказ в микрофоне: вход текстом работает, повторная проверка — по нажатию', async () => {
    mic.getUserMedia.mockRejectedValue(new DOMException('', 'NotAllowedError'));
    const { user, say } = await open([preview()], { hear: () => reply(200, {}) });
    await user.click(await button('Сказать команду'));
    expect(await screen.findByRole('alert')).toHaveTextContent('Нет доступа к микрофону');
    expect(mic.getUserMedia).toHaveBeenCalledOnce();
    await user.click(await button('Проверить ещё раз'));
    await waitFor(() => expect(mic.getUserMedia).toHaveBeenCalledTimes(2));
    await say('фраза');
    expect(await button('Записать 1 тайтл')).toBeEnabled();
  });

  it('во время записи готовый черновик не записать', async () => {
    const { user, say } = await open([preview()], { hear: () => reply(200, {}) });
    await say('фраза');
    await user.click(await button('Сказать команду'));
    await button('Остановить и распознать');
    expect(await button('Записать 1 тайтл')).toBeDisabled();
    await user.click(screen.getByRole('button', { name: 'Отмена' }));
    expect(await button('Записать 1 тайтл')).toBeEnabled();
  });

  it('на устройстве: до «Разобрать» в сети нет ни звука, ни текста', async () => {
    vi.spyOn(engine, 'prepare').mockResolvedValue({} as Worker);
    vi.spyOn(engine.localRecognizer, 'transcribe').mockResolvedValue('ещё две серии');
    selectMode('device');
    const { user, previews, heard } = await open([preview()], { deviceAllowed: true });
    await record(user);
    expect(await screen.findByDisplayValue('ещё две серии')).toBeInTheDocument();
    expect(screen.getByText(/Проверьте текст/)).toBeInTheDocument();
    expect(previews()).toHaveLength(0);
    expect(heard).toHaveLength(0);
    await user.click(await button('Разобрать'));
    expect(await button('Записать 1 тайтл')).toBeEnabled();
    expect(previews()).toHaveLength(1);
  });

  it('распознавание выключено: остаётся ввод текстом', async () => {
    const { say } = await open([preview()], { deviceAllowed: true });
    expect(screen.queryByRole('button', { name: 'Сказать команду' })).toBeNull();
    await say('фраза');
    expect(await button('Записать 1 тайтл')).toBeEnabled();
  });
});
