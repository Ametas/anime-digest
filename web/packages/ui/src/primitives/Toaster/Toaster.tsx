import { Check, CircleAlert, Info, X } from 'lucide-react';
import type { CSSProperties } from 'react';
import { Toaster as Sonner, toast } from 'sonner';
import styles from './Toaster.module.css';

export interface ToasterProps {
  /** Подпись области для скринридера: тексты приходят снаружи (i18n). */
  label?: string;
}

/**
 * Контейнер уведомлений: вверху по центру, чтобы не спорить с нижним меню на телефоне и полем ввода чата. Очередь, свайп, паузу под курсором и роль
 * `status` даёт sonner, вид целиком наш. Вызываем по смыслу: `toast.success` — получилось, `toast.error` — нет, `toast` — просто сообщение.
 */
export function Toaster({ label }: ToasterProps) {
  return (
    <Sonner
      position="top-center"
      theme="system"
      containerAriaLabel={label}
      visibleToasts={3}
      gap={10}
      // предел ширины плашки: сама она по ширине текста
      style={{ '--width': '30rem' } as CSSProperties}
      offset={{ top: 'max(24px, env(safe-area-inset-top, 0px))' }}
      mobileOffset={{ top: 'max(12px, env(safe-area-inset-top, 0px))', left: 12, right: 12 }}
      icons={{ success: <Check size={16} />, error: <CircleAlert size={16} />, info: <Info size={16} />, close: <X size={14} /> }}
      toastOptions={{
        unstyled: true,
        duration: 4500,
        classNames: { toast: styles.toast, icon: styles.icon, content: styles.content, title: styles.title, description: styles.description, actionButton: styles.action },
      }}
    />
  );
}

export { toast };
