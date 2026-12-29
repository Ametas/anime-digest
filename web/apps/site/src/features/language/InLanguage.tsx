import { pickLanguage, useTranslation } from '@anime-hub/i18n';
import { useQueryClient } from '@tanstack/react-query';
import { type ReactNode, useEffect, useState } from 'react';

/**
 * Показывает содержимое на языке профиля. Русские тексты есть сразу, остальные догружаются; до первой загрузки на экране пусто, а при смене языка
 * в настройках старые тексты остаются, пока не придут новые. Словарь не загрузился — сайт остаётся на прежнем языке.
 */
export function InLanguage({ wanted, children }: { wanted: string | null | undefined; children: ReactNode }) {
  const { i18n } = useTranslation();
  const client = useQueryClient();
  const language = pickLanguage(wanted);
  const [ready, setReady] = useState(i18n.language === language);
  useEffect(() => {
    let current = true;
    const turn = async () => {
      if (language === 'en' && !i18n.hasResourceBundle('en', 'site')) {
        const { english } = await import('./english');
        for (const [ns, texts] of Object.entries(english)) i18n.addResourceBundle('en', ns, texts);
      }
      if (!current) return;
      const changed = i18n.language !== language;
      // раньше самих текстов: по `lang` страницы открытые ручки отвечают на нужном языке
      document.documentElement.lang = language;
      if (changed) await i18n.changeLanguage(language);
      // то, что уже загружено на прежнем языке, перечитываем
      if (changed) void client.invalidateQueries({ predicate: (q) => q.state.data !== undefined && q.queryKey[0] !== 'me' });
      // заголовок вкладки пришёл с сервера на прежнем языке; экраны со своим заголовком поставят его поверх. У английской страницы гостя он уже свой
      if (changed && language !== 'ru') document.title = i18n.t('title', { ns: 'site' });
    };
    void turn().catch((e: unknown) => console.warn('language', e)).finally(() => { if (current) setReady(true); });
    return () => { current = false; };
  }, [i18n, language, client]);
  return ready ? <>{children}</> : null;
}
