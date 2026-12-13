export function preload(load: () => Promise<unknown>) {
  const connection = (navigator as Navigator & { connection?: { saveData?: boolean; effectiveType?: string } }).connection;
  if (connection?.saveData || ['slow-2g', '2g', '3g'].includes(connection?.effectiveType ?? '')) return;
  // При открытии ошибку обработает экран или роутер. Предзагрузка не должна прерывать текущий экран.
  void load().catch(() => undefined);
}
