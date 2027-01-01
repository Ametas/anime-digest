import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { capture, toPcm } from './capture';
import * as engine from './localEngine';
import { serverRecognizer } from './recognizer';
import { selectMode } from './preference';
import { PROFILE_KEY } from '../session';
import { SpeechWarmup } from './SpeechWarmup';
import { VoiceInput, type Destination } from './VoiceInput';

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => { resolve = done; });
  return { promise, resolve };
}

function audio(...channels: number[][]) {
  return {
    numberOfChannels: channels.length, sampleRate: 16_000, length: channels[0]!.length,
    getChannelData: (index: number) => Float32Array.from(channels[index]!),
  } as AudioBuffer;
}

class Recorder {
  state = 'inactive';
  onstop?: () => void;
  ondataavailable?: (event: { data: Blob }) => void;
  start() { this.state = 'recording'; }
  stop() {
    this.state = 'inactive';
    this.ondataavailable?.({ data: new Blob(['mock']) });
    this.onstop?.();
  }
}

function device() {
  const track = Object.assign(new EventTarget(), { readyState: 'live', stop: vi.fn() });
  const stream = { getTracks: () => [track], getAudioTracks: () => [track] } as unknown as MediaStream;
  const getUserMedia = vi.fn(async () => stream);
  vi.stubGlobal('isSecureContext', true);
  Object.defineProperty(navigator, 'mediaDevices', { configurable: true, value: { getUserMedia } });
  vi.stubGlobal('MediaRecorder', Recorder);
  vi.stubGlobal('OfflineAudioContext', class { async decodeAudioData() { return audio([1, -1]); } });
  return { track, stream, getUserMedia };
}

const status = { languages: ['ru', 'en', 'uk'], max_seconds: 30, sample_rate_hz: 16000, requests_per_minute: 10 };
const json = (v: unknown) => Response.json(v);
const button = (name: string) => screen.findByRole('button', { name });

/** Профиль уже в кеше, как на экранах сайта за `SessionGate`. */
function signedIn(speechDevice = true) {
  const client = new QueryClient();
  client.setQueryData(PROFILE_KEY, { features: { speech_device: speechDevice } });
  return client;
}

async function setup(send = async () => json({ text: 'Фририн' }), note?: string) {
  const mic = device();
  const post = vi.fn<(request: Request) => Promise<Response>>(() => send());
  vi.stubGlobal('fetch', vi.fn((req: Request) => req.method === 'POST' ? post(req) : Promise.resolve(json(status))));
  const apply = vi.fn();
  const destination: Destination = note === undefined
    ? { kind: 'search', min: 2, max: 100, apply }
    : { kind: 'note', current: note, max: 1000, apply };
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  const view = render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={signedIn()}>
        <UiProvider><MemoryRouter><VoiceInput {...destination} /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  const user = userEvent.setup();
  await user.click(await button(note === undefined ? 'Голосовой поиск' : 'Продиктовать заметку'));
  expect(mic.getUserMedia).not.toHaveBeenCalled();
  const start = () => user.click(screen.getByRole('button', { name: 'Начать запись' }));
  const finish = async () => user.click(await button('Остановить и распознать'));
  return { ...mic, user, post, apply, start, finish, unmount: view.unmount };
}

const originalDevices = Object.getOwnPropertyDescriptor(navigator, 'mediaDevices');
afterEach(() => {
  vi.restoreAllMocks();
  localStorage.removeItem('neksa.speech.mode');
  vi.useRealTimers();
  vi.unstubAllGlobals();
  if (originalDevices) Object.defineProperty(navigator, 'mediaDevices', originalDevices);
  else Reflect.deleteProperty(navigator, 'mediaDevices');
});

describe('голосовой ввод', () => {
  it('смешивает каналы, ограничивает длину и пишет signed PCM16LE', () => {
    const data = toPcm(audio([1, -1, 0.5, 0, 0], [1, -1, 0, 0, 1]), 4);
    expect([...new Uint8Array(data)]).toEqual([255, 127, 0, 128, 0, 32, 0, 0]);
  });

  it('по лимиту автоматически освобождает микрофон до декодирования', async () => {
    const { track } = device();
    vi.useFakeTimers();
    const stopped = vi.fn(() => expect(track.stop).toHaveBeenCalled());
    const recording = capture({ signal: new AbortController().signal, seconds: 30, rate: 16000, onStart: vi.fn(), onStop: stopped });
    await vi.advanceTimersByTimeAsync(29_999);
    expect(stopped).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect((await recording).byteLength).toBe(4);
    expect(stopped).toHaveBeenCalledOnce();
  });

  it('не заменяет заметку пустым результатом', async () => {
    const { start, finish, apply, post } = await setup(async () => json({ text: '  ' }), 'Заметка');
    await start();
    await finish();
    expect(await screen.findByRole('alert')).toHaveTextContent('Речь не распознана');
    expect(apply).not.toHaveBeenCalled();
    expect(post).toHaveBeenCalledOnce();
  });

  it('показывает время ожидания и не повторяет отправку при перегрузке', async () => {
    const { start, finish, apply, post } = await setup(async () => new Response(null, { status: 429, headers: { 'Retry-After': '12' } }));
    await start();
    await finish();
    expect(await screen.findByRole('alert')).toHaveTextContent('через 12 с');
    expect(post).toHaveBeenCalledOnce();
    expect(apply).not.toHaveBeenCalled();
  });

  it('передаёт только PCM, поиск получает только проверенный текст', async () => {
    const { user, track, post, start, finish, apply } = await setup();
    await start();
    expect(post).not.toHaveBeenCalled();
    await finish();
    const field = await screen.findByRole('textbox', { name: 'Расшифровка' });
    expect(track.stop).toHaveBeenCalled();
    const request = post.mock.calls[0]![0];
    expect(request.url).toMatch(/\/api\/v1\/me\/speech\?lang=ru$/);
    expect(request.headers.get('Content-Type')).toBe('application/octet-stream');
    expect([...new Uint8Array(await request.arrayBuffer())]).toEqual([255, 127, 0, 128]);
    expect(post).toHaveBeenCalledTimes(1);
    await user.clear(field);
    await user.type(field, 'Фрирен');
    expect(apply).not.toHaveBeenCalled();
    await user.click(await button('Найти'));
    expect(apply).toHaveBeenCalledWith('Фрирен');
  });

  it('учитывает перенос при добавлении заметки и позволяет заменить текст', async () => {
    const { user, start, finish, apply } = await setup(undefined, 'я'.repeat(994));
    await start();
    await finish();
    expect(await button('Добавить к заметке')).toBeDisabled();
    expect(apply).not.toHaveBeenCalled();
    await user.click(await button('Заменить текст'));
    expect(apply).toHaveBeenCalledWith('Фририн');
  });

  it('при отказе не отправляет звук и даёт отменить повторную запись', async () => {
    const { getUserMedia, user, start, track, post } = await setup();
    getUserMedia.mockRejectedValueOnce(new DOMException('denied', 'NotAllowedError'));
    await start();
    expect(await screen.findByRole('alert')).toHaveTextContent('Нет доступа');
    await start();
    await user.click(await button('Отмена'));
    await waitFor(() => expect(track.stop).toHaveBeenCalled());
    expect(post).not.toHaveBeenCalled();
  });

  it('останавливает микрофон, даже когда разрешение пришло после закрытия', async () => {
    const { getUserMedia, stream, start, track, unmount, post } = await setup();
    const pending = deferred<MediaStream>();
    getUserMedia.mockReturnValueOnce(pending.promise);
    await start();
    unmount();
    pending.resolve(stream);
    await waitFor(() => expect(track.stop).toHaveBeenCalled());
    expect(post).not.toHaveBeenCalled();
  });

  it('потеря устройства прерывает запись без отправки', async () => {
    const { start, track, post } = await setup();
    await start();
    await act(async () => { track.dispatchEvent(new Event('ended')); });
    expect(await screen.findByRole('alert')).toHaveTextContent('Микрофон недоступен');
    expect(post).not.toHaveBeenCalled();
  });

  it('отменяет запрос, отбрасывает запоздалый результат и не повторяет отправку', async () => {
    const pending = deferred<Response>();
    const { user, start, finish, post, apply } = await setup(() => pending.promise);
    await start();
    await finish();
    await waitFor(() => expect(post).toHaveBeenCalledOnce());
    await user.keyboard('{Escape}');
    await waitFor(() => expect(post.mock.calls[0]![0].signal.aborted).toBe(true));
    await act(async () => { pending.resolve(json({ text: 'не искать' })); });
    expect(apply).not.toHaveBeenCalled();
    expect(screen.queryByText('не искать')).toBeNull();
    expect(post).toHaveBeenCalledOnce();
  });
});

describe('приватная диктовка', () => {
  it('локальное распознавание не проверяет сервер и не передаёт ему запись или черновик', async () => {
    selectMode('device');
    vi.spyOn(engine, 'prepare').mockResolvedValue({} as Worker);
    const local = vi.spyOn(engine.localRecognizer, 'transcribe').mockResolvedValue('Локальный результат');
    const { user, start, finish, apply } = await setup();
    await button('Начать запись');
    await start();
    await finish();
    expect(await screen.findByRole('textbox', { name: 'Расшифровка' })).toHaveValue('Локальный результат');
    expect(local).toHaveBeenCalledOnce();
    expect(fetch).not.toHaveBeenCalled();
    expect(apply).not.toHaveBeenCalled();
    await user.click(await button('Найти'));
    expect(apply).toHaveBeenCalledWith('Локальный результат');
  });

  it('при сбое модели не делает повтор на сервере и не меняет заметку', async () => {
    selectMode('warm');
    vi.spyOn(engine, 'prepare').mockResolvedValue({} as Worker);
    vi.spyOn(engine.localRecognizer, 'transcribe').mockRejectedValue(Error());
    const { start, finish, apply } = await setup(undefined, 'Старая заметка');
    await button('Начать запись');
    await start();
    await finish();
    expect(await screen.findByRole('alert')).toHaveTextContent('Звук не отправлен');
    expect(apply).not.toHaveBeenCalled();
    expect(fetch).not.toHaveBeenCalled();
  });

  it('при утрате весов не запрашивает микрофон и не меняет режим', async () => {
    selectMode('device');
    vi.spyOn(engine, 'prepare').mockRejectedValue(Error());
    const { getUserMedia } = await setup();
    expect(await screen.findByText(/Не удалось запустить модель/)).toBeInTheDocument();
    expect(getUserMedia).not.toHaveBeenCalled();
    expect(fetch).not.toHaveBeenCalled();
    expect(localStorage.getItem('neksa.speech.mode')).toBe('device');
  });

  it('перед отправкой повторно проверяет режим даже без события другой вкладки', async () => {
    vi.stubGlobal('fetch', vi.fn());
    localStorage.setItem('neksa.speech.mode', 'device');
    await expect(serverRecognizer.transcribe(new ArrayBuffer(16), 'ru', new AbortController().signal)).rejects.toThrow();
    expect(fetch).not.toHaveBeenCalled();
  });

  it('смена режима останавливает активную запись без отправки', async () => {
    const { start, track, post } = await setup();
    await start();
    await button('Остановить и распознать');
    act(() => selectMode('device'));
    await waitFor(() => expect(track.stop).toHaveBeenCalled());
    expect(post).not.toHaveBeenCalled();
  });

  it('выключен в админке: микрофона и прогрева нет, сервер вместо устройства не спрашиваем', async () => {
    device();
    selectMode('warm');
    vi.stubGlobal('fetch', vi.fn());
    const prepare = vi.spyOn(engine, 'prepare').mockResolvedValue({} as Worker);
    const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
    const client = signedIn(false);
    render(
      <I18nextProvider i18n={i18n}>
        <QueryClientProvider client={client}>
          <UiProvider><MemoryRouter><SpeechWarmup /><VoiceInput kind="search" min={2} max={100} apply={vi.fn()} /></MemoryRouter></UiProvider>
        </QueryClientProvider>
      </I18nextProvider>,
    );
    await new Promise((done) => { setTimeout(done, 50); });
    expect(screen.queryByRole('button', { name: 'Голосовой поиск' })).toBeNull();
    expect(prepare).not.toHaveBeenCalled();
    expect(fetch).not.toHaveBeenCalled();
    act(() => { client.setQueryData(PROFILE_KEY, { features: { speech_device: true } }); });
    expect(await button('Голосовой поиск')).toBeInTheDocument();
    await waitFor(() => expect(prepare).toHaveBeenCalled());
  });
});
