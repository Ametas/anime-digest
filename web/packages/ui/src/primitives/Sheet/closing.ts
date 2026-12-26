import { createContext, useContext } from 'react';

/** Закрывается ли шторка. Её содержимое в это время не перерисовывается (`Kept`), поэтому пропсами об этом не сказать, а контекст доходит. */
export const SheetClosing = createContext(false);

/** `true`, пока шторка, внутри которой элемент, уезжает: пора проиграть свой уход. */
export const useSheetClosing = () => useContext(SheetClosing);
