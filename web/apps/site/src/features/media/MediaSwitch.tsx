import { useTranslation } from '@anime-hub/i18n';
import { Segmented } from '@anime-hub/ui';
import { MEDIA } from './model';
import { useMedia } from './useMedia';
import styles from './MediaSwitch.module.css';

/** «Аниме / Манга» над поиском и дневником. Пока манга выключена, переключателя нет. */
export function MediaSwitch({ inline }: { /** В строке с другими элементами: компактный, на узком месте — во всю ширину. */ inline?: boolean } = {}) {
  const { t } = useTranslation('site');
  const { media, setMedia, available } = useMedia();
  if (!available) return null;
  return <Segmented size={inline ? 'sm' : 'md'} block={inline} className={inline ? styles.inline : styles.switch} aria-label={t('media.label')} value={media} onValueChange={setMedia} options={MEDIA.map((m) => ({ value: m, label: t(`media.${m}`) }))} />;
}
