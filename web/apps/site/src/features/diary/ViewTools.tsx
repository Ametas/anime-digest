import { useTranslation } from '@anime-hub/i18n';
import { Chip, Segmented } from '@anime-hub/ui';
import { MODES, type ViewMode } from './model';
import styles from './ViewTools.module.css';

interface Props {
  mode: ViewMode;
  onMode: (mode: ViewMode) => void;
  grouped?: boolean;
  /** Без него чипа «По франшизам» нет (у манги франшиз нет). */
  onGrouped?: (grouped: boolean) => void;
}

/** Вид списка («Обложки»/«Список») и чип «По франшизам». Первый — выбор экрана на этом устройстве, второй — настройка дневника в API. */
export function ViewTools({ mode, onMode, grouped, onGrouped }: Props) {
  const { t } = useTranslation('site');
  return (
    <div className={styles.tools}>
      <Segmented aria-label={t('diary.view.label')} value={mode} onValueChange={onMode} options={MODES.map((m) => ({ value: m, label: t(`diary.view.${m}`) }))} />
      {onGrouped && <Chip pressed={grouped ?? false} onPressedChange={onGrouped}>{t('diary.grouped')}</Chip>}
    </div>
  );
}
