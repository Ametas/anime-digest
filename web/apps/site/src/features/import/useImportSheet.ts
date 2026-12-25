import { useParamSheet } from '../settings/useSettingsSheet';

/** Шторка импорта (`?import=1`): из настроек открывается вместо них, а не поверх. */
export const useImportSheet = () => useParamSheet('import', ['settings']);
