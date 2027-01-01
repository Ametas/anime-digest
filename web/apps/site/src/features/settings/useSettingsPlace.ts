import { useMedia } from '@anime-hub/ui';
import { useLocation, useNavigate, useSearchParams } from 'react-router';
import { cameFromSheet } from '../diary/useOpenTitle';
import { parentOf, type Place, placeOf, sectionOf } from './sections';
import { SETTINGS_KEY } from './useSettingsSheet';

/** С этой ширины окна в шторку помещаются список разделов и сам раздел рядом. */
const WIDE = '(min-width: 66rem)';

/**
 * Где человек в настройках и как оттуда уйти. Место лежит в адресе (`?settings=notify`): на раздел можно дать ссылку. На телефоне переход
 * внутрь — новая запись истории с пометкой `fromSheet`, поэтому «Назад» браузера и Telegram возвращает к списку; на широкой шторке разделы
 * сменяют друг друга в одной записи, и «Назад» закрывает настройки.
 */
export function useSettingsPlace() {
  const [params] = useSearchParams();
  const { state } = useLocation();
  const navigate = useNavigate();
  const wide = useMedia(WIDE);
  const asked = placeOf(params.get(SETTINGS_KEY));
  const place: Place = wide ? sectionOf(asked) : asked;
  const searchOf = (to: Place) => {
    const next = new URLSearchParams(params);
    next.set(SETTINGS_KEY, to === 'root' ? '1' : to);
    return `?${next}`;
  };
  const back = () => {
    if (cameFromSheet(state)) void navigate(-1);
    else void navigate({ search: searchOf(parentOf(place)) }, { replace: true });
  };
  return {
    wide,
    place,
    searchOf,
    go: (to: Place) => void navigate({ search: searchOf(to) }, wide ? { replace: true } : { state: { fromSheet: true } }),
    /** Вернуться на уровень выше; на списке и на широкой шторке возвращаться некуда. */
    back: wide || place === 'root' ? undefined : back,
  };
}
