import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { DigestPanel } from './DigestPanel';

afterEach(() => vi.unstubAllGlobals());

it('позволяет собрать тест при выключенном канале и не меняет расписание', async () => {
  const calls = stubApi((c) => ({ body: c.method === 'POST'
    ? { enabled: false, test_state: 'queued', preview: 'Новый выпуск' }
    : { enabled: false } }));
  await renderApp(<DigestPanel onSchedule={() => {}} />);
  await userEvent.click((await screen.findAllByRole('combobox', { name: 'Автор' }))[1]!);
  await userEvent.click(await screen.findByRole('option', { name: 'Ая' }));
  await userEvent.click(screen.getByRole('button', { name: /Собрать и отправить/ }));
  expect(await screen.findByText('Новый выпуск')).toBeVisible();
  expect(calls.find((c) => c.method === 'POST')).toMatchObject({
    path: '/v1/admin/channel/digest/test', body: { author: 'Ая', day: null },
  });
  expect(calls.some((c) => c.method === 'PUT')).toBe(false);
});

it.each([
  [true, 'Реплику автора написала выбранная модель'],
  [false, 'Использована запасная реплика автора'],
] as const)('показывает источник подписи после доставки, генерация %s', async (generated, label) => {
  stubApi(() => ({ body: { enabled: false, test_state: 'tested', test_generated: generated } }));
  await renderApp(<DigestPanel onSchedule={() => {}} />);
  expect(await screen.findByText(label)).toBeVisible();
});

it('публикует сегодняшний дайджест вне расписания после подтверждения', async () => {
  const calls = stubApi(() => ({ body: { enabled: false } }));
  await renderApp(<DigestPanel onSchedule={() => {}} />);
  await userEvent.click(await screen.findByRole('button', { name: 'Опубликовать сейчас' }));
  expect(calls.some((c) => c.method === 'POST')).toBe(false);
  await userEvent.click(screen.getByRole('button', { name: 'Точно опубликовать в канале?' }));
  expect(calls.find((c) => c.method === 'POST')).toMatchObject({ path: '/v1/admin/channel/digest/publish', body: { author: null } });
});

it.each([['Обновить список серий', false], ['Переписать реплику', true]] as const)('вышедший дайджест обновляется в канале: %s', async (name, rewrite) => {
  const calls = stubApi(() => ({ body: { enabled: false, daily_state: 'published' } }));
  await renderApp(<DigestPanel onSchedule={() => {}} />);
  await userEvent.click(await screen.findByRole('button', { name }));
  expect(calls.find((c) => c.method === 'POST')).toMatchObject({ path: '/v1/admin/channel/digest/update', body: { rewrite } });
  expect(screen.queryByRole('button', { name: 'Опубликовать сейчас' })).toBeNull();
});
