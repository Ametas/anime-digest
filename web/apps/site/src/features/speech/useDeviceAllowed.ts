import { useProfile } from '../session';

/** Разрешил ли администратор распознавание на устройстве (`speech_device`). Приходит с профилем: отдельных запросов о речи приватный режим не делает. */
export const useDeviceAllowed = () => useProfile().data?.features?.speech_device === true;
