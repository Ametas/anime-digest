import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { useState } from 'react';
import { type Period, StatsPeriodPicker, StatsScreen } from '../../features/stats';

export function StatsPage() {
  const { t } = useTranslation('site');
  const [period, setPeriod] = useState<Period>('all');
  return (
    <main>
      <PageHeader title={t('nav.stats')} caption={<StatsPeriodPicker value={period} onChange={setPeriod} />} />
      <StatsScreen period={period} />
    </main>
  );
}
