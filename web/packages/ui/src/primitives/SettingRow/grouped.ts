import { createContext, useContext } from 'react';

const Grouped = createContext(false);

/** Строки и выбор внутри `SettingGroup` рисуются без своих рамок и отступов: их задаёт карточка группы. */
export const GroupedProvider = Grouped.Provider;
export const useGrouped = () => useContext(Grouped);
