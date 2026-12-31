import { useTranslation } from '@anime-hub/i18n';
import { Segmented } from '@anime-hub/ui';
import { useSearchParams } from 'react-router';
import type { Channel } from './useEditorial';

/** Какой канал открыт: аниме или манга (`?ch=manga`). */
export function useChannel(): Channel {
  const [params] = useSearchParams();
  return params.get('ch') === 'manga' ? 'manga' : 'anime';
}

/** Переключатель канала. Рубрика и выпуск в адресе относятся к прежнему каналу, поэтому сбрасываются. */
export function ChannelSwitch() {
  const { t } = useTranslation('admin');
  const channel = useChannel();
  const [, setParams] = useSearchParams();
  return <Segmented size="sm" aria-label={t('editorial.channel.label')} value={channel} onValueChange={(ch) => setParams(ch === 'manga' ? { ch } : {}, { replace: true })}
    options={(['anime', 'manga'] as const).map((value) => ({ value, label: t(`editorial.channel.${value}`) }))} />;
}
