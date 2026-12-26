import { useSearchParams } from 'react-router';
import { useSources } from '../search/hooks';
import { type Media, MEDIA_PARAM } from './model';

/** Раздел экрана — в адресе (`?media=manga`): «Назад» и ссылка его помнят, поиск и дневник понимают одинаково. Включена ли манга, решает API. */
export function useMedia() {
  const [params, setParams] = useSearchParams();
  const on = useSources().data?.manga;
  const media: Media = params.get(MEDIA_PARAM) === 'manga' && on !== false ? 'manga' : 'anime';
  const setMedia = (next: Media) => setParams((prev) => {
    const to = new URLSearchParams(prev);
    if (next === 'manga') to.set(MEDIA_PARAM, next);
    else to.delete(MEDIA_PARAM);
    return to;
  });
  return { media, setMedia, available: on === true };
}
