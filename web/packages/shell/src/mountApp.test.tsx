import { commonResources } from '@anime-hub/i18n';
import { screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { mountApp } from './mountApp';

describe('mountApp', () => {
  it('монтирует маршруты в контейнер', async () => {
    const container = document.createElement('div');
    document.body.append(container);
    await mountApp({
      resources: { ru: { ...commonResources.ru } },
      routes: [{ path: '*', Component: () => <h1>Привет</h1> }],
      container,
    });
    expect(await screen.findByRole('heading', { name: 'Привет' })).toBeTruthy();
  });

  it('без контейнера и без #root падает с понятной ошибкой', async () => {
    await expect(mountApp({ resources: { ru: {} }, routes: [] })).rejects.toThrow('#root');
  });
});
