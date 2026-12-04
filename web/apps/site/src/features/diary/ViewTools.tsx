import { useTranslation } from '@anime-hub/i18n';
import { Segmented, SwitchField } from '@anime-hub/ui';
import { MODES, type ViewMode } from './model';
import styles from './ViewTools.module.css';

interface Props {
  mode: ViewMode;
  onMode: (mode: ViewMode) => void;
  grouped: boolean;
  onGrouped: (grouped: boolean) => void;
}

/** Вид списка («Обложки»/«Список») и переключатель «По франшизам». Первый — выбор экрана на этом устройстве, второй — настройка дневника в API. */
export function ViewTools({ mode, onMode, grouped, onGrouped }: Props) {
  const { t } = useTranslation('site');
  return (
    <div className={styles.tools}>
      <Segmented aria-label={t('diary.view.label')} value={mode} onValueChange={onMode} options={MODES.map((m) => ({ value: m, label: t(`diary.view.${m}`) }))} />
      <SwitchField label={t('diary.grouped')} checked={grouped} onCheckedChange={onGrouped} />
    </div>
  );
}
