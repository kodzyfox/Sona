import { invoke } from '@tauri-apps/api/core';
import { decodeFile } from './import';

// Only used by --self-test. Exercise the webview decoder and binary IPC with
// one second of silence in the same format as a user-selected WAV.
export async function probeFile() {
  const wav = new Uint8Array(44 + 32000);
  const header = new DataView(wav.buffer);
  const ascii = new TextEncoder();
  wav.set(ascii.encode('RIFF'));
  header.setUint32(4, wav.length - 8, true);
  wav.set(ascii.encode('WAVEfmt '), 8);
  header.setUint32(16, 16, true);
  header.setUint16(20, 1, true);
  header.setUint16(22, 1, true);
  header.setUint32(24, 16000, true);
  header.setUint32(28, 32000, true);
  header.setUint16(32, 2, true);
  header.setUint16(34, 16, true);
  wav.set(ascii.encode('data'), 36);
  header.setUint32(40, wav.length - 44, true);
  const file = new File([wav], 'silence.wav', { type: 'audio/wav' });
  const pcm = await decodeFile(file, new AbortController().signal);
  await invoke('import_audio', pcm);
}
