import { useTranslation } from '@anime-hub/i18n';
import { Segmented, Switch } from '@anime-hub/ui';
import { useId } from 'react';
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
  const id = useId();
  return (
    <div className={styles.tools}>
      <Segmented aria-label={t('diary.view.label')} value={mode} onValueChange={onMode} options={MODES.map((m) => ({ value: m, label: t(`diary.view.${m}`) }))} />
      <span className={styles.group}>
        <Switch id={id} checked={grouped} onCheckedChange={onGrouped} />
        <label htmlFor={id}>{t('diary.grouped')}</label>
      </span>
    </div>
  );
}
