import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { START_KEYS } from '../../startKeys';
import { useAccessStatus } from '../access/useAccess';
import { useDiarySettings } from '../diary';
import { useAppearance } from '../look';
import { useEntitlements } from '../plan';
import { seedStart } from './start';
import { useProfile } from './useProfile';

const start = {
  entitlements: { features: [], plan: { code: 'pro', name: 'Pro' } },
  appearance: { fx: true, holiday: null, season: null, updated_at: null },
  diary_settings: { group_franchises: true, list_public: false, main_story_only: false, notify_new_episodes: true, preferred_source: null, updated_at: null },
  list_view: { status: null, sort: 'recent', genre_id: null, rating: null, tracked: false },
};

function Screen() {
  const [plan, appearance, access, settings] = [useEntitlements(), useAppearance(), useAccessStatus(), useDiarySettings()];
  return <p>{[plan.data?.plan?.code, appearance.data?.fx, access.isSuccess && access.data === null, settings.data?.group_franchises].join(' ')}</p>;
}
function App() {
  return useProfile().isSuccess ? <Screen /> : null;
}

function open(me: object) {
  const asked: string[] = [];
  vi.stubGlobal('fetch', async (request: Request) => {
    const url = new URL(request.url);
    asked.push(url.pathname.replace('/api', '') + url.search);
    return url.pathname.endsWith('/v1/me') ? new Response(JSON.stringify(me), { headers: { 'content-type': 'application/json' } }) : new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
  });
  render(<QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { staleTime: 30_000, retry: false } } })}><App /></QueryClientProvider>);
  return asked;
}

afterEach(() => vi.unstubAllGlobals());

describe('первый экран одним запросом', () => {
  it('фичи берут данные из ответа профиля и сами ничего не спрашивают', async () => {
    const asked = open({ user_id: 1, start: { ...start, access: null } });
    expect(await screen.findByText('pro true true true')).toBeInTheDocument();
    expect(asked).toEqual(['/v1/me?start=true']);
  });

  it('про админа сервер не знал сразу — спрашивает только эта фича', async () => {
    const asked = open({ user_id: 1, start });
    expect(await screen.findByText('pro true true true')).toBeInTheDocument();
    expect(asked).toEqual(['/v1/me?start=true', '/v1/auth/access/status']);
  });

  it('не затирает то, что обновилось позже, и то, что человек поменял сам', () => {
    const client = new QueryClient();
    client.setQueryData(START_KEYS.entitlements, 'свежее', { updatedAt: 200 });
    client.setQueryData(START_KEYS.appearance, 'старое', { updatedAt: 50 });
    client.setQueryData(START_KEYS.listView, 'выбор человека', { updatedAt: 50 });
    seedStart(client, start as never, 100);
    expect(client.getQueryData(START_KEYS.entitlements)).toBe('свежее');
    expect(client.getQueryData(START_KEYS.appearance)).toEqual(start.appearance);
    expect(client.getQueryData(START_KEYS.listView)).toBe('выбор человека');
    expect(client.getQueryData(START_KEYS.diarySettings)).toEqual(start.diary_settings);
    expect(client.getQueryState(START_KEYS.access)).toBeUndefined();
  });
});
