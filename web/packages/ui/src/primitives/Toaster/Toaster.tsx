import { Toaster as Sonner, toast } from 'sonner';

/** Контейнер уведомлений. Очередь, анимацию и роль `status` даёт sonner; вызываем `toast(...)`. */
export function Toaster() {
  return <Sonner position="bottom-center" theme="system" toastOptions={{ style: { background: 'var(--paper)', color: 'var(--ink)', border: 0, borderRadius: 'var(--r-pill)', fontWeight: 700, fontSize: '0.8125rem' } }} />;
}

export { toast };
