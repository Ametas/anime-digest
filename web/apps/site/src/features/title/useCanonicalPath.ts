import { useEffect } from 'react';
import { useLocation, useNavigate } from 'react-router';

/** Страница ищется по id: адрес с другим словом (или без него) заменяется каноническим, без новой записи в истории. */
export function useCanonicalPath(canonical: string | null) {
  const navigate = useNavigate();
  const location = useLocation();
  useEffect(() => {
    if (canonical && location.pathname !== canonical) navigate({ pathname: canonical, search: location.search }, { replace: true });
  }, [canonical, location.pathname, location.search, navigate]);
}
