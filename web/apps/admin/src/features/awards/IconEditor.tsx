import { useTranslation } from '@anime-hub/i18n';
import { Button, FileDrop, Slider, toast } from '@anime-hub/ui';
import { type PointerEvent, useEffect, useRef, useState } from 'react';
import { centered, clamp, DISK, drag, OUT, rect, ZOOM_MAX, ZOOM_MIN, type Placement } from './iconMath';
import { type Frame, useUploadIcon } from './hooks';
import styles from './IconEditor.module.css';

const SHOWN = 280;
const NUDGE = 16;

/** Рисует картинку в канву по положению: общий код предпросмотра (512 px) и итогового PNG (1024 px). */
function paint(canvas: HTMLCanvasElement, img: ImageBitmap, p: Placement) {
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const k = canvas.width / OUT;
  const r = rect(img.width, img.height, p);
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(img, r.x * k, r.y * k, r.width * k, r.height * k);
}

/**
 * Редактор иконки награды: выбранный файл показывается в круге рамки, его можно двигать (мышью, пальцем или кнопками), увеличивать и
 * центрировать. «Загрузить» отдаёт серверу готовый квадрат 1024×1024: уровни разрешения он нарезает сам.
 */
export function IconEditor({ rarity, frames, onUploaded }: { rarity: string; frames: Frame[]; onUploaded: (id: string, preview: string) => void }) {
  const { t } = useTranslation('admin');
  const [img, setImg] = useState<ImageBitmap | null>(null);
  const [place, setPlace] = useState<Placement>(centered);
  const preview = useRef<HTMLCanvasElement>(null);
  const last = useRef<{ x: number; y: number } | null>(null);
  const upload = useUploadIcon();
  const frame = frames.find((f) => f.rarity === rarity) ?? frames[0];

  useEffect(() => {
    if (img && preview.current) paint(preview.current, img, place);
  }, [img, place]);
  useEffect(() => () => img?.close(), [img]);

  const open = (files: File[]) => {
    const file = files[0];
    if (!file) return;
    // не blob:-адрес и не <img>: CSP страницы запрещает blob: в img-src, поэтому файл декодируется напрямую в битмап
    createImageBitmap(file).then(
      (next) => { setImg((prev) => { prev?.close(); return next; }); setPlace(centered); },
      () => toast.error(t('awards.icon.unreadable')),
    );
  };
  const move = (dx: number, dy: number) => setPlace((p) => clamp({ ...p, dx: p.dx + dx, dy: p.dy + dy }));
  const send = () => {
    if (!img) return;
    const out = document.createElement('canvas');
    out.width = out.height = OUT;
    paint(out, img, place);
    out.toBlob((blob) => {
      if (!blob) return toast.error(t('awards.icon.failed'));
      upload.mutate(blob, {
        onSuccess: (info) => { onUploaded(info.id, out.toDataURL('image/png')); toast.success(t('awards.icon.uploaded')); },
        onError: () => toast.error(t('awards.icon.failed')),
      });
    }, 'image/png');
  };
  const pointer = {
    onPointerDown: (e: PointerEvent<HTMLCanvasElement>) => { e.currentTarget.setPointerCapture(e.pointerId); last.current = { x: e.clientX, y: e.clientY }; },
    onPointerMove: (e: PointerEvent<HTMLCanvasElement>) => {
      if (!last.current) return;
      const { x, y } = last.current;
      last.current = { x: e.clientX, y: e.clientY };
      setPlace((p) => drag(p, e.clientX - x, e.clientY - y, SHOWN * DISK));
    },
    onPointerUp: () => { last.current = null; },
    onPointerCancel: () => { last.current = null; },
  };

  return (
    <div className={styles.editor}>
      <FileDrop label={t('awards.icon.choose')} accept="image/png,image/jpeg,image/webp" onFiles={open}>
        <span>{img ? t('awards.icon.another') : t('awards.icon.drop')}</span>
      </FileDrop>
      {img && (
        <div className={styles.work}>
          <div className={styles.stage} style={{ width: SHOWN, height: SHOWN }}>
            {frame && <img className={styles.frame} src={`data:image/svg+xml;base64,${frame.artwork}`} alt="" width={SHOWN} height={SHOWN} />}
            <canvas ref={preview} className={styles.picture} width={512} height={512} aria-label={t('awards.icon.preview')} {...pointer} />
          </div>
          <div className={styles.controls}>
            <Slider label={t('awards.icon.zoom')} min={ZOOM_MIN} max={ZOOM_MAX} step={0.05} value={place.zoom} valueLabel={`${place.zoom.toFixed(2)}×`}
              onValueChange={(zoom) => setPlace((p) => clamp({ ...p, zoom }))} />
            <div className={styles.nudge} role="group" aria-label={t('awards.icon.move')}>
              <Button size="sm" aria-label={t('awards.icon.up')} onClick={() => move(0, -NUDGE)}>↑</Button>
              <Button size="sm" aria-label={t('awards.icon.left')} onClick={() => move(-NUDGE, 0)}>←</Button>
              <Button size="sm" aria-label={t('awards.icon.right')} onClick={() => move(NUDGE, 0)}>→</Button>
              <Button size="sm" aria-label={t('awards.icon.down')} onClick={() => move(0, NUDGE)}>↓</Button>
            </div>
            <Button size="sm" onClick={() => setPlace(centered)}>{t('awards.icon.center')}</Button>
            <p className={styles.hint}>{t('awards.icon.hint')}</p>
            <Button variant="fill" loading={upload.isPending} onClick={send}>{t('awards.icon.upload')}</Button>
          </div>
        </div>
      )}
    </div>
  );
}
