import { cropRect } from './model';

/** Кадр без полос интерфейса плеера (подпись серии, кнопки): обрезка в браузере, на сервер уходит JPEG. `null` — обрезать нечем (нет поддержки холста). */
export async function cropFrame(file: Blob): Promise<Blob | null> {
  if (typeof createImageBitmap !== 'function') return null;
  const bitmap = await createImageBitmap(file);
  try {
    const [x, y, w, h] = cropRect(bitmap.width, bitmap.height);
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext('2d');
    if (!ctx) return null;
    ctx.drawImage(bitmap, x, y, w, h, 0, 0, w, h);
    return await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/jpeg', 0.92));
  } finally {
    bitmap.close();
  }
}
