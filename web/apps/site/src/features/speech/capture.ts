/** Захват живёт до остановки, отмены или потери устройства. Декодирование не требует аудиовыхода. */
export function supportsCapture() {
  return window.isSecureContext === true && typeof navigator.mediaDevices?.getUserMedia === 'function'
    && typeof MediaRecorder !== 'undefined' && typeof OfflineAudioContext !== 'undefined';
}

export class CaptureError extends Error {
  constructor(readonly reason: 'denied' | 'device' | 'decode') { super(reason); }
}

/** Декодер Web Audio сам пересчитывает частоту в частоту контекста. У стереомикрофона берём среднее каналов. */
export function toPcm(buffer: AudioBuffer, maxSamples: number): ArrayBuffer {
  const count = Math.min(buffer.length, maxSamples);
  const bytes = new ArrayBuffer(count * 2);
  const view = new DataView(bytes);
  const channels = Array.from({ length: buffer.numberOfChannels }, (_, i) => buffer.getChannelData(i));
  for (let i = 0; i < count; i++) {
    let sample = 0;
    for (const channel of channels) sample += channel[i]!;
    const scaled = Math.round(sample * 32768 / channels.length);
    view.setInt16(i * 2, Math.max(-32768, Math.min(32767, scaled)), true);
  }
  return bytes;
}

interface Options {
  signal: AbortSignal;
  seconds: number;
  rate: number;
  onStart: (stop: () => void) => void;
  onStop: () => void;
  /** Громкость 0…1 примерно десять раз в секунду. */
  onLevel?: (level: number) => void;
}

export async function capture(options: Options) {
  const { signal, seconds, rate, onStop } = options;
  let stream: MediaStream;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1 } });
  } catch (e) {
    throw new CaptureError(e instanceof DOMException && e.name === 'NotAllowedError' ? 'denied' : 'device');
  }

  let blob: Blob;
  try {
    // Разрешение могло прийти уже после закрытия панели.
    signal.throwIfAborted();
    blob = await record(stream, options);
  } catch {
    throw new CaptureError('device');
  } finally {
    for (const track of stream.getTracks()) track.stop();
  }

  signal.throwIfAborted();
  onStop();
  try {
    const context = new OfflineAudioContext(1, 1, rate);
    const audio = await context.decodeAudioData(await blob.arrayBuffer());
    signal.throwIfAborted();
    if (!audio.length || audio.sampleRate !== rate) throw new CaptureError('decode');
    return toPcm(audio, rate * seconds);
  } catch {
    throw new CaptureError('decode');
  }
}

/** Уровень звука для шкалы. Вспомогательный: не завёлся — запись идёт без него. Сам звук никуда, кроме анализатора, не попадает. */
function meter(stream: MediaStream, onLevel: (level: number) => void): () => void {
  if (typeof AudioContext === 'undefined') return () => {};
  const context = new AudioContext();
  const analyser = context.createAnalyser();
  const wave = new Float32Array(analyser.fftSize);
  context.createMediaStreamSource(stream).connect(analyser);
  const timer = window.setInterval(() => {
    analyser.getFloatTimeDomainData(wave);
    const loudness = Math.sqrt(wave.reduce((sum, x) => sum + x * x, 0) / wave.length);
    // речь вполголоса — около 0,03: корень растягивает тихую часть шкалы
    onLevel(Math.min(1, Math.sqrt(loudness * 4)));
  }, 100);
  return () => { window.clearInterval(timer); void context.close(); };
}

function record(stream: MediaStream, { signal, seconds, onStart, onLevel }: Options) {
  return new Promise<Blob>((resolve, reject) => {
    const recorder = new MediaRecorder(stream);
    const chunks: Blob[] = [];
    const tracks = stream.getAudioTracks();
    if (!tracks.length || tracks.some((track) => track.readyState === 'ended')) throw new CaptureError('device');
    let stopped = false;
    let quiet = () => {};
    const cleanup = () => {
      quiet();
      window.clearTimeout(timer);
      signal.removeEventListener('abort', cancel);
      for (const track of tracks) track.removeEventListener('ended', cancel);
    };
    const stop = () => {
      if (recorder.state === 'recording') {
        stopped = true;
        recorder.stop();
        for (const track of tracks) track.stop();
      }
    };
    const cancel = () => {
      cleanup();
      reject(new CaptureError('device'));
      if (recorder.state !== 'inactive') recorder.stop();
    };
    recorder.onerror = cancel;
    recorder.ondataavailable = (event) => { if (!signal.aborted) chunks.push(event.data); };
    recorder.onstop = () => {
      cleanup();
      if (stopped && !signal.aborted) resolve(new Blob(chunks, { type: recorder.mimeType }));
      else reject(new CaptureError('device'));
    };
    recorder.start();
    for (const track of tracks) track.addEventListener('ended', cancel);
    signal.addEventListener('abort', cancel, { once: true });
    const timer = window.setTimeout(stop, seconds * 1000);
    onStart(stop);
    try { if (onLevel) quiet = meter(stream, onLevel); } catch { /* шкалы не будет, запись продолжается */ }
  });
}
