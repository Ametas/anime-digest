import { useEffect } from 'react';
import { useLocation, useNavigate } from 'react-router';
import { listen, post } from './bridge';
import { inTelegram } from './launch';

const OPEN_DIALOG = '[role="dialog"][data-state="open"]';

/** Есть ли куда вернуться: маршрутизатор хранит номер записи истории в её состоянии. */
const hasPast = () => ((window.history.state as { idx?: number } | null)?.idx ?? 0) > 0;

/**
 * Кнопка «Назад» в шапке Telegram. Открыта шторка — закрывает её, иначе ведёт на прошлый экран. На первом экране без шторок её нет, там Telegram
 * показывает «Закрыть».
 */
export function useBackButton(): void {
  const navigate = useNavigate();
  const { key } = useLocation();

  useEffect(() => {
    if (!inTelegram()) return;
    const update = () => post('web_app_setup_back_button', { is_visible: hasPast() || document.querySelector(OPEN_DIALOG) !== null });
    update();
    // шторки рисуются в конце страницы: следим только за её прямыми потомками
    const watch = new MutationObserver(update);
    watch.observe(document.body, { childList: true });
    return () => watch.disconnect();
  }, [key]);

  useEffect(() => {
    if (!inTelegram()) return;
    return listen('back_button_pressed', () => {
      if (document.querySelector(OPEN_DIALOG)) document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      else if (hasPast()) void navigate(-1);
    });
  }, [navigate]);
}
