import { tr } from './locale.svelte';
const maxSeconds = 600;
const sampleRate = 16000;

// Inspect the duration before decoding a compressed file into memory.
function checkDuration(file: File, signal: AbortSignal) {
  return new Promise<void>((resolve, reject) => {
    const url = URL.createObjectURL(file);
    const audio = new Audio();
    const timeout = setTimeout(() => done(tr('Не удалось определить длительность файла.')), 12000);
    const cancel = () => done(tr('Отменено'));
    function done(error?: string) {
      clearTimeout(timeout);
      signal.removeEventListener('abort', cancel);
      audio.onloadedmetadata = audio.onerror = null;
      audio.removeAttribute('src');
      URL.revokeObjectURL(url);
      if (error) reject(new Error(error));
      else resolve();
    }
    audio.preload = 'metadata';
    audio.onloadedmetadata = () => {
      if (!Number.isFinite(audio.duration) || audio.duration <= 0)
        done(tr('Не удалось определить длительность. Попробуй WAV или MP3.'));
      else if (audio.duration > maxSeconds) done(tr('Выбери запись до 10 минут.'));
      else done();
    };
    audio.onerror = () => done(tr('Не удалось прочитать файл. Попробуй WAV или MP3.'));
    signal.addEventListener('abort', cancel, { once: true });
    audio.src = url;
  });
}

// No microphone or playback. The file stays in the webview. Only bounded,
// 16 kHz mono PCM is passed to the recognition worker.
export async function decodeFile(file: File, signal: AbortSignal) {
  if (!file.size) throw new Error(tr('В файле нет звука.'));
  if (file.size > 64 * 1024 * 1024) throw new Error(tr('Выбери файл до 64 МБ.'));
  await checkDuration(file, signal);
  const bytes = await file.arrayBuffer();
  signal.throwIfAborted();
  const context = new OfflineAudioContext(1, 1, sampleRate);
  const sound = await context.decodeAudioData(bytes).catch(() => {
    throw new Error(tr('Формат аудио не поддерживается. Попробуй WAV или MP3.'));
  });
  signal.throwIfAborted();
  if (!sound.length || sound.length > maxSeconds * sampleRate)
    throw new Error(tr('Выбери запись до 10 минут.'));
  const channels = Array.from({ length: sound.numberOfChannels }, (_, i) =>
    sound.getChannelData(i),
  );
  const pcm = new Int16Array(sound.length);
  for (let i = 0; i < sound.length; i++) {
    let v = 0;
    for (const channel of channels) v += channel[i];
    pcm[i] = Math.round(Math.max(-1, Math.min(1, v / channels.length)) * 32767);
  }
  return new Uint8Array(pcm.buffer);
}
