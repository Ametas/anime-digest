import * as ToggleGroup from '@radix-ui/react-toggle-group';
import styles from './ThemePicker.module.css';

export interface ThemeOption<T extends string> {
  value: T;
  label: string;
}

export interface ThemePickerProps<T extends string> {
  value: T;
  onValueChange: (value: T) => void;
  options: readonly ThemeOption<T>[];
  /** Сезон, в оттенке которого рисуются образцы. */
  season: string;
  'aria-label': string;
}

/** Выбор темы образцами: каждая карточка — кусочек страницы в цветах своей темы (`data-look-preview` в `themes.css`), под ним название. */
export function ThemePicker<T extends string>({ value, onValueChange, options, season, ...rest }: ThemePickerProps<T>) {
  return (
    <ToggleGroup.Root
      type="single"
      value={value}
      onValueChange={(next) => { if (next) onValueChange(next as T); }}
      className={styles.picker}
      aria-label={rest['aria-label']}
    >
      {options.map((o) => (
        <ToggleGroup.Item key={o.value} value={o.value} className={styles.item}>
          <span className={styles.page} data-look-preview="" data-look={o.value} data-season={season} aria-hidden="true"><i /><i /><i /></span>
          {o.label}
        </ToggleGroup.Item>
      ))}
    </ToggleGroup.Root>
  );
}
