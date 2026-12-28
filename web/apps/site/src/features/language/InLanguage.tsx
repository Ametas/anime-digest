import { pickLanguage, useTranslation } from '@anime-hub/i18n';
import { type ReactNode, useEffect, useState } from 'react';

/**
 * Показывает содержимое на языке профиля. Русские тексты есть сразу, остальные догружаются; до первой загрузки на экране пусто, а при смене языка
 * в настройках старые тексты остаются, пока не придут новые. Словарь не загрузился — сайт остаётся на прежнем языке.
 */
export function InLanguage({ wanted, children }: { wanted: string | null | undefined; children: ReactNode }) {
  const { i18n } = useTranslation();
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
      if (i18n.language !== language) await i18n.changeLanguage(language);
      document.documentElement.lang = language;
      // заголовок вкладки пришёл с сервера по-русски; экраны со своим заголовком поставят его поверх
      if (language !== 'ru') document.title = i18n.t('title', { ns: 'site' });
    };
    void turn().catch((e: unknown) => console.warn('language', e)).finally(() => { if (current) setReady(true); });
    return () => { current = false; };
  }, [i18n, language]);
  return ready ? <>{children}</> : null;
}
