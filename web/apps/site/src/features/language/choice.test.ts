import { afterEach, describe, expect, it, vi } from 'vitest';
import { CHOSEN, readChoice, takeMove, wantedLanguage } from './choice';

const CHROME = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36';

function browser(languages: string[], timeZone: string, userAgent = CHROME) {
  vi.stubGlobal('navigator', { languages, userAgent, webdriver: false });
  vi.spyOn(Intl, 'DateTimeFormat').mockReturnValue({ resolvedOptions: () => ({ timeZone }) } as never);
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  localStorage.clear();
  sessionStorage.clear();
  window.history.replaceState(null, '', '/');
});

describe('язык гостя', () => {
  it.each([
    ['русский браузер, пояс любой: VPN и переезд не важны', ['ru-RU', 'en'], 'America/New_York', 'ru'],
    ['английская система в Москве', ['en-US', 'en'], 'Europe/Moscow', null],
    ['русский среди языков', ['en-US', 'ru'], 'Europe/Berlin', null],
    ['украинский браузер', ['uk-UA'], 'Europe/Warsaw', null],
    ['пояс скрыт браузером', ['en-US'], 'UTC', null],
    ['языки неизвестны', [], 'Europe/Berlin', null],
    ['иностранец', ['en-US', 'en'], 'America/New_York', 'en'],
    ['иностранец с другим языком', ['pt-BR', 'pt'], 'America/Sao_Paulo', 'en'],
  ])('%s', (_, languages, zone, wanted) => {
    browser(languages, zone);
    expect(wantedLanguage()).toBe(wanted);
  });

  it('роботов не трогаем: иначе поисковик не увидит русских страниц', () => {
    for (const agent of ['Googlebot/2.1', 'YandexRenderResourcesBot/1.0', 'Google-InspectionTool/1.0', 'HeadlessChrome/143']) {
      browser(['en-US'], 'America/Los_Angeles', `Mozilla/5.0 (compatible; ${agent}) Chrome/143 Safari/537.36`);
      expect(wantedLanguage(), agent).toBeNull();
    }
  });

  it('выбор по ссылке главнее браузера, метка из адреса пропадает', () => {
    browser(['ru-RU'], 'Europe/Moscow');
    window.history.replaceState(null, '', `/en/anime?genres=drama${CHOSEN}`);
    readChoice();
    expect(window.location.pathname + window.location.search + window.location.hash).toBe('/en/anime?genres=drama');
    expect(wantedLanguage()).toBe('en');
  });

  it('без хранилища язык сам не меняется: выбор было бы не запомнить', () => {
    browser(['en-US'], 'America/New_York');
    vi.stubGlobal('localStorage', { getItem: () => { throw new Error('denied'); } });
    expect(wantedLanguage()).toBeNull();
  });

  it('о переходе спрашивают один раз', () => {
    sessionStorage.setItem('language-moved', '1');
    expect([takeMove(), takeMove()]).toEqual([true, false]);
  });
});
