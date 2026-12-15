import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { AwardsScreen } from './AwardsScreen';
import { IconEditor } from './IconEditor';

const art = 'PHN2Zz48L3N2Zz4=';
const rule = (over: object = {}) => ({
  code: 'loyal_dog', position: 2, kind: 'titles', params: { ids: ['50392', '58505'] }, goal: 2, rarity: 'epic', icon: 'paw', icon_id: null,
  title: 'Верный пёс', condition: 'Полностью посмотреть два сезона', hint: null, replies: { witty: 'Хороший мальчик.', warm: null, dramatic: null },
  enabled: true, artwork: art, artwork_url: null, ...over,
});
const frames = ['common', 'uncommon', 'rare', 'epic', 'legendary', 'mythic'].map((rarity) => ({ rarity, artwork: art }));

afterEach(() => vi.unstubAllGlobals());

function api(extra: Parameters<typeof stubApi>[0] = () => undefined) {
  return stubApi((c) => {
    const own = extra(c);
    if (own) return own;
    if (c.path === '/v1/admin/achievements/rules' && c.method === 'GET') return { body: [rule(), rule({ code: 'prodigal', position: 5, kind: 'returned', params: {}, goal: 1, rarity: 'rare', icon: 'heart', title: 'Блудный зритель', enabled: false })] };
    if (c.path === '/v1/admin/achievements/frames') return { body: frames };
    return undefined;
  });
}

describe('конструктор наград', () => {
  it('список правил: название, условие, вид, редкость и пометка «Выключено»', async () => {
    api();
    await renderApp(<AwardsScreen />);
    expect(await screen.findByRole('button', { name: 'Верный пёс' })).toBeInTheDocument();
    expect(screen.getAllByText('Полностью посмотреть два сезона')).toHaveLength(2);
    expect(screen.getByText('Выключено')).toBeInTheDocument();
    expect(screen.getAllByText('Конкретные тайтлы').length).toBeGreaterThan(0);
  });

  it('правка правила: сохранить нельзя без причины, в API уходит полное правило с репликами', async () => {
    const calls = api((c) => (c.method === 'PUT' && c.path === '/v1/admin/achievements/rules/loyal_dog' ? { body: rule() } : undefined));
    await renderApp(<AwardsScreen />);
    await userEvent.click(await screen.findByRole('button', { name: 'Верный пёс' }));
    const dialog = await screen.findByRole('dialog', { name: 'Верный пёс' });
    const save = within(dialog).getByRole('button', { name: 'Сохранить' });
    expect(save).toBeDisabled();
    await userEvent.type(within(dialog).getByLabelText('Намёк до получения (необязательно)'), 'Два сезона и никакой жалости');
    await userEvent.type(within(dialog).getByLabelText('Причина изменения (попадёт в аудит)'), 'Намёк');
    expect(save).toBeEnabled();
    await userEvent.click(save);
    await waitFor(() => expect(calls.some((c) => c.method === 'PUT')).toBe(true));
    const put = calls.find((c) => c.method === 'PUT')!.body as Record<string, unknown>;
    expect(put).toMatchObject({
      kind: 'titles', params: { ids: ['50392', '58505'] }, goal: 2, rarity: 'epic', icon: 'paw', icon_id: null, title: 'Верный пёс',
      hint: 'Два сезона и никакой жалости', replies: { witty: 'Хороший мальчик.', warm: null, dramatic: null }, enabled: true, reason: 'Намёк',
    });
  });

  it('подбор тайтлов: находит по каталогу и добавляет только тайтлы с id Shikimori', async () => {
    api((c) => (c.path === '/v1/admin/achievements/titles' ? { body: [
      { title_id: 1, name: 'Раб спецотряда 3', name_orig: 'Mato', kind: 'tv', year: 2026, poster_url: null, shikimori_id: '61001', franchise_id: 9 },
      { title_id: 2, name: 'Только в каталоге', name_orig: 'x', kind: 'tv', year: 2026, poster_url: null, shikimori_id: null, franchise_id: null },
    ] } : undefined));
    await renderApp(<AwardsScreen />);
    await userEvent.click(await screen.findByRole('button', { name: 'Верный пёс' }));
    const dialog = await screen.findByRole('dialog', { name: 'Верный пёс' });
    await userEvent.type(within(dialog).getByLabelText('Найти тайтл в каталоге'), 'раб');
    const hit = await within(dialog).findByText('Раб спецотряда 3');
    expect(hit).toBeInTheDocument();
    expect(within(dialog).getByText('не подходит')).toBeInTheDocument();
    await userEvent.click(within(dialog).getAllByRole('button', { name: 'Добавить' })[0]!);
    expect(within(dialog).getAllByText('Раб спецотряда 3')).toHaveLength(2); // метка выбранного и результат поиска
    expect(within(dialog).getAllByRole('button', { name: /^Убрать:/ })).toHaveLength(3);
  });
});

describe('редактор иконки', () => {
  it('файл открывается, масштаб и сдвиг меняются, на сервер уходит PNG 1024×1024', async () => {
    const sent: Blob[] = [];
    vi.stubGlobal('fetch', async (input: RequestInfo | URL, init?: RequestInit) => {
      const req = input instanceof Request ? input : new Request(input, init);
      sent.push(await req.clone().blob());
      return new Response(JSON.stringify({ id: 'f1f1f1f1-0000-4000-8000-000000000001', width: 1024, levels: 4 }), { status: 200, headers: { 'content-type': 'application/json' } });
    });
    vi.stubGlobal('URL', Object.assign(URL, { createObjectURL: () => 'blob:x', revokeObjectURL: () => undefined }));
    class FakeImage { width = 2000; height = 1000; onload: (() => void) | null = null; onerror: (() => void) | null = null; set src(_: string) { queueMicrotask(() => this.onload?.()); } }
    vi.stubGlobal('Image', FakeImage);
    const ctx = { clearRect: vi.fn(), drawImage: vi.fn(), imageSmoothingQuality: '' };
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(ctx as never);
    const blob = new Blob(['png'], { type: 'image/png' });
    vi.spyOn(HTMLCanvasElement.prototype, 'toBlob').mockImplementation((cb) => cb(blob));
    vi.spyOn(HTMLCanvasElement.prototype, 'toDataURL').mockReturnValue('data:image/png;base64,AAAA');
    const onUploaded = vi.fn();
    await renderApp(<IconEditor rarity="epic" frames={frames} onUploaded={onUploaded} />);
    const input = document.querySelector('input[type=file]') as HTMLInputElement;
    await userEvent.upload(input, new File(['x'], 'dog.png', { type: 'image/png' }));
    expect(await screen.findByRole('slider', { name: 'Масштаб' })).toHaveValue('1');
    fireEvent.change(screen.getByRole('slider', { name: 'Масштаб' }), { target: { value: '2' } });
    expect(screen.getByText('2.00×')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Влево' }));
    await userEvent.click(screen.getByRole('button', { name: 'По центру' }));
    expect(screen.getByRole('slider', { name: 'Масштаб' })).toHaveValue('1');
    await userEvent.click(screen.getByRole('button', { name: 'Загрузить иконку' }));
    await waitFor(() => expect(onUploaded).toHaveBeenCalledWith('f1f1f1f1-0000-4000-8000-000000000001', 'data:image/png;base64,AAAA'));
    expect(sent).toHaveLength(1);
    expect(ctx.drawImage).toHaveBeenCalled();
  });
});
