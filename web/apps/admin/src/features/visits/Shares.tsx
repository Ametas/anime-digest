import type { components } from '@anime-hub/api/admin';
import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Bars, Panel } from '@anime-hub/ui';
import { usePercent } from '../../shared/format';

interface Props {
  title: string;
  aside?: string;
  items: readonly components['schemas']['VisitShare'][];
  label: (key: string) => string;
}

/** Один разрез: доли визитов полосами. Доля считается от показанных строк. */
export function Shares({ title, aside, items, label }: Props) {
  const { t } = useTranslation('admin');
  const { number } = useFormat();
  const percent = usePercent();
  const sum = items.reduce((total, i) => total + i.count, 0);
  return (
    <Panel title={title} aside={aside} flow>
      {items.length > 0
        ? <Bars aria-label={title} items={items.map((i) => ({ key: i.key, label: label(i.key), value: i.count, valueLabel: `${number(i.count)} · ${percent(i.count / sum)}` }))} />
        : <p>{t('visits.empty')}</p>}
    </Panel>
  );
}
