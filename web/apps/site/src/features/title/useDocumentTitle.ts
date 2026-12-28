import { useEffect } from 'react';

/**
 * Заголовок вкладки страницы; при уходе с неё — название сайта. Заголовок, с которым страница пришла с сервера, подробнее (вид, число серий), и его же
 * видит поисковик, поэтому он остаётся.
 */
export function useDocumentTitle(name: string | undefined, text: string, site: string) {
  useEffect(() => {
    if (!name) return;
    if (!document.title.startsWith(name)) document.title = text;
    return () => { document.title = site; };
  }, [name, text, site]);
}
