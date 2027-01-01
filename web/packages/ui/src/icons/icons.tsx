import type { ReactNode, SVGProps } from 'react';
import styles from './icons.module.css';

/** Линейная иконка 24×24: цвет берёт у текста (`currentColor`), скринридеру не видна — смысл несёт подпись рядом. */
function Icon({ children, ...rest }: SVGProps<SVGSVGElement> & { children: ReactNode }) {
  return (
    <svg viewBox="0 0 24 24" className={styles.icon} aria-hidden="true" focusable="false" {...rest}>
      {children}
    </svg>
  );
}

export const HomeIcon = () => <Icon><path d="M4 11l8-7 8 7v9a1 1 0 0 1-1 1h-4v-6H9v6H5a1 1 0 0 1-1-1z" /></Icon>;
export const DiaryIcon = () => <Icon><path d="M5 4h11a3 3 0 0 1 3 3v13H8a3 3 0 0 1-3-3V4z" /><path d="M9 8h6M9 12h6" /></Icon>;
export const ScheduleIcon = () => <Icon><rect x="4" y="5" width="16" height="15" rx="2" /><path d="M4 10h16M9 3v4M15 3v4" /></Icon>;
export const SearchIcon = () => <Icon><circle cx="11" cy="11" r="6.5" /><path d="M20 20l-4.2-4.2" /></Icon>;
export const StatsIcon = () => <Icon><path d="M5 20V10M12 20V4M19 20v-7" /></Icon>;
export const FriendsIcon = () => <Icon><circle cx="9" cy="8" r="3.2" /><path d="M3.5 19c.4-3.3 2.7-5.2 5.5-5.2s5.1 1.9 5.5 5.2" /><circle cx="17" cy="9" r="2.4" /><path d="M16.5 14c2.4.1 3.9 1.7 4.2 4.2" /></Icon>;
export const ProfileIcon = () => <Icon><circle cx="12" cy="8.5" r="3.6" /><path d="M4.8 20c.5-3.8 3.2-6 7.2-6s6.7 2.2 7.2 6" /></Icon>;
export const SparkIcon = () => <Icon><path d="M12 3l2.1 5.9L20 11l-5.9 2.1L12 19l-2.1-5.9L4 11l5.9-2.1z" /><path d="M19 3v3M17.5 4.5h3" /></Icon>;
/** Рекомендации: сердце. */
export const HeartIcon = () => <Icon><path d="M12 20s-7.5-4.6-7.5-10.2A4.3 4.3 0 0 1 12 7.2a4.3 4.3 0 0 1 7.5 2.6C19.5 15.4 12 20 12 20z" /></Icon>;
export const ShieldIcon = () => <Icon><path d="M12 3l7 3v5.5c0 4.4-2.9 7.7-7 9.5-4.1-1.8-7-5.1-7-9.5V6l7-3z" /><path d="M9 12l2.2 2.2L15.5 10" /></Icon>;
/** «Ещё»: остальные разделы, не поместившиеся в нижнюю панель на узком экране. */
/** Кнопка открывает панель или список под собой. */
export const DownIcon = () => <Icon><path d="m6 9 6 6 6-6" /></Icon>;
export const MoreIcon = () => <Icon><circle cx="5.5" cy="12" r="1.4" /><circle cx="12" cy="12" r="1.4" /><circle cx="18.5" cy="12" r="1.4" /></Icon>;
export const EyeIcon = () => <Icon><path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z" /><circle cx="12" cy="12" r="2.8" /></Icon>;
export const PlusIcon = () => <Icon><path d="M12 5v14M5 12h14" /></Icon>;
export const CheckIcon = () => <Icon><path d="M5 12.5l4.5 4.5L19 7.5" /></Icon>;
/** Тариф: бриллиант. */
export const PlanIcon = () => <Icon><path d="M7 4h10l4 5-9 11L3 9z" /><path d="M3 9h18M9.5 9L12 20l2.5-11M7 4l2.5 5L12 4l2.5 5L17 4" /></Icon>;
export const SettingsIcon = () => <Icon><path d="M4 7h9M19 7h1M4 17h1M11 17h9" /><circle cx="16" cy="7" r="2.2" /><circle cx="8" cy="17" r="2.2" /></Icon>;
export const SunIcon = () => <Icon><circle cx="12" cy="12" r="4.2" /><path d="M12 2.5v2.6M12 18.9v2.6M2.5 12h2.6M18.9 12h2.6M5.3 5.3l1.9 1.9M16.8 16.8l1.9 1.9M5.3 18.7l1.9-1.9M16.8 7.2l1.9-1.9" /></Icon>;
export const MoonIcon = () => <Icon><path d="M20.5 14.2A8.6 8.6 0 0 1 9.8 3.5a8.6 8.6 0 1 0 10.7 10.7z" /></Icon>;
export const ContrastIcon = () => <Icon><circle cx="12" cy="12" r="8.6" /><circle cx="12" cy="12" r="3.6" fill="currentColor" stroke="none" /></Icon>;
export const CloseIcon = () => <Icon><path d="M6 6l12 12M18 6L6 18" /></Icon>;
/** Отправить сообщение: стрелка вверх. */
export const SendIcon = () => <Icon><path d="M12 19V5M6 11l6-6 6 6" /></Icon>;
export const ChevronLeftIcon = () => <Icon><path d="M15 5l-7 7 7 7" /></Icon>;
export const ChevronRightIcon = () => <Icon><path d="M9 5l7 7-7 7" /></Icon>;
export const PencilIcon = () => <Icon><path d="M4 20l1-4.5L16.5 4 20 7.5 8.5 19z" /><path d="M14 6.5l3.5 3.5" /></Icon>;
export const MicrophoneIcon = () => <Icon><rect x="9" y="2" width="6" height="13" rx="3" /><path d="M5 10v2a7 7 0 0 0 14 0v-2M12 19v3M9 22h6" /></Icon>;
/** Уведомления: колокольчик. */
export const BellIcon = () => <Icon><path d="M6 16v-5a6 6 0 0 1 12 0v5l1.5 2h-15z" /><path d="M10 20.5h4" /></Icon>;
/** Язык и время: глобус. */
export const GlobeIcon = () => <Icon><circle cx="12" cy="12" r="8.6" /><path d="M3.4 12h17.2M12 3.4c3 2.6 3.6 5.4 3.6 8.6s-.6 6-3.6 8.6c-3-2.6-3.6-5.4-3.6-8.6s.6-6 3.6-8.6z" /></Icon>;
