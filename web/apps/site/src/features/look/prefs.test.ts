import { beforeEach, describe, expect, it } from 'vitest';
import { DEFAULT_PREFS } from './model';
import { parsePrefs, resetPrefsCache, setPrefs, usePrefs } from './prefs';
import { renderHook, act } from '@testing-library/react';

beforeEach(() => { localStorage.clear(); resetPrefsCache(); });

describe('личные настройки вида', () => {
  it('пустое и испорченное хранилище — значения по умолчанию', () => {
    expect(parsePrefs(null)).toEqual(DEFAULT_PREFS);
    expect(parsePrefs('{oops')).toEqual(DEFAULT_PREFS);
    expect(parsePrefs('{"look":"neon","season":"monsoon","fx":"yes"}')).toEqual(DEFAULT_PREFS);
  });

  it('известные значения читаются как есть', () => {
    expect(parsePrefs('{"look":"light","season":"autumn","fx":false,"fest":false,"mascotOn":false,"mascot":"rei","pose":"glasses","eyesTheme":true}')).toEqual({ look: 'light', season: 'autumn', fx: false, fest: false, mascotOn: false, mascot: 'rei', pose: 'glasses', eyesTheme: true });
    // поза другого маскота
    expect(parsePrefs('{"mascot":"aya","pose":"glasses"}').pose).toBe('auto');
    // маскота убрали из библиотеки — снова «каждый день новый»
    expect(parsePrefs('{"mascot":"nobody"}').mascot).toBe('daily');
    expect(parsePrefs('{"season":"auto"}').season).toBe('auto');
  });

  it('смена сохраняется на устройстве и сообщается подписчикам', () => {
    const { result } = renderHook(() => usePrefs());
    expect(result.current.look).toBe('amoled');
    act(() => setPrefs({ look: 'night', fx: false }));
    expect(result.current).toMatchObject({ look: 'night', fx: false, fest: true });
    expect(JSON.parse(localStorage.getItem('look-prefs')!)).toMatchObject({ look: 'night', fx: false });
  });
});
