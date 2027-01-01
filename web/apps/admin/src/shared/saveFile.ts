/** Отдаёт браузеру файл на скачивание. Обычной ссылкой на API этого не сделать: ошибка шлюза сохранилась бы файлом. */
export function saveFile(name: string, data: Blob): void {
  const url = URL.createObjectURL(data);
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  // сразу отзывать нельзя: часть браузеров начинает чтение после щелчка
  window.setTimeout(() => URL.revokeObjectURL(url), 60_000);
}
