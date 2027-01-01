import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { PROFILE_KEY } from '../session';
import * as store from './modelStore';
import { selectMode } from './preference';
import { SpeechSettings } from './SpeechSettings';

async function show(allowed: boolean, version?: string) {
  vi.spyOn(store, 'supportsLocal').mockReturnValue(true);
  const installed = vi.spyOn(store, 'installed').mockResolvedValue(version);
  const client = new QueryClient();
  client.setQueryData(PROFILE_KEY, { features: { speech_device: allowed } });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={client}><UiProvider><SpeechSettings /></UiProvider></QueryClientProvider>
    </I18nextProvider>,
  );
  await vi.waitFor(() => expect(installed).toHaveBeenCalled());
}
const mode = () => screen.queryByRole('combobox', { name: 'Распознавание речи' });

beforeEach(() => { vi.stubGlobal('fetch', vi.fn()); });
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  localStorage.removeItem('neksa.speech.mode');
});

describe('настройка распознавания речи', () => {
  it('включено: можно выбрать устройство и загрузить модель', async () => {
    await show(true);
    await userEvent.click(mode()!);
    await userEvent.click(await screen.findByRole('option', { name: 'На устройстве' }));
    expect(await screen.findByRole('button', { name: 'Загрузить модель' })).toBeEnabled();
  });

  it('выключено: новому человеку строки нет', async () => {
    await show(false);
    expect(mode()).toBeNull();
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('выключено: выбравший устройство видит причину, может удалить модель и сам перейти на сервер', async () => {
    selectMode('warm');
    await show(false, 'v1');
    expect(screen.getByText(/сейчас отключено/)).toBeInTheDocument();
    expect(await screen.findByRole('button', { name: 'Удалить модель' })).toBeEnabled();
    expect(screen.queryByRole('button', { name: 'Загрузить заново' })).toBeNull();
    expect(screen.queryByRole('switch')).toBeNull();
    expect(localStorage.getItem('neksa.speech.mode')).toBe('warm');
    await userEvent.click(mode()!);
    await userEvent.click(await screen.findByRole('option', { name: 'На сервере' }));
    expect(localStorage.getItem('neksa.speech.mode')).toBe('server');
  });
});
