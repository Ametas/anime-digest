import { vi } from 'vitest';

export function audio(...channels: number[][]) {
  return {
    numberOfChannels: channels.length, sampleRate: 16_000, length: channels[0]!.length,
    getChannelData: (index: number) => Float32Array.from(channels[index]!),
  } as AudioBuffer;
}

class Recorder {
  state = 'inactive';
  onstop?: () => void;
  ondataavailable?: (event: { data: Blob }) => void;
  start() { this.state = 'recording'; }
  stop() {
    this.state = 'inactive';
    this.ondataavailable?.({ data: new Blob(['mock']) });
    this.onstop?.();
  }
}

/** Микрофон, который пишет два отсчёта и отпускает дорожку по остановке. */
export function device() {
  const track = Object.assign(new EventTarget(), { readyState: 'live', stop: vi.fn() });
  const stream = { getTracks: () => [track], getAudioTracks: () => [track] } as unknown as MediaStream;
  const getUserMedia = vi.fn(async () => stream);
  vi.stubGlobal('isSecureContext', true);
  Object.defineProperty(navigator, 'mediaDevices', { configurable: true, value: { getUserMedia } });
  vi.stubGlobal('MediaRecorder', Recorder);
  vi.stubGlobal('OfflineAudioContext', class { async decodeAudioData() { return audio([1, -1]); } });
  return { track, stream, getUserMedia };
}

const original = Object.getOwnPropertyDescriptor(navigator, 'mediaDevices');
/** `vi.unstubAllGlobals` свойство `navigator` не возвращает. */
export function removeDevice() {
  if (original) Object.defineProperty(navigator, 'mediaDevices', original);
  else Reflect.deleteProperty(navigator, 'mediaDevices');
}
