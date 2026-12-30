import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';

const app = resolve(process.argv[2] ?? 'src-tauri/target/release/bundle/macos/Sona.app');
execFileSync('codesign', ['--verify', '--deep', '--strict', app]);
const signed = execFileSync('codesign', ['--display', '--entitlements', '-', '--xml', app]);
function plist(input) {
  return JSON.parse(execFileSync('plutil', ['-convert', 'json', '-o', '-', '-'], { input }));
}
if (!signed.length || plist(signed)['com.apple.security.device.audio-input'] !== true) {
  throw new Error('В подписи Sona отсутствует право на аудиовход.');
}
const info = execFileSync('plutil', [
  '-convert',
  'json',
  '-o',
  '-',
  resolve(app, 'Contents/Info.plist'),
]);
if (!JSON.parse(info).NSMicrophoneUsageDescription?.trim()) {
  throw new Error('В Info.plist отсутствует описание доступа к микрофону.');
}
console.log('Sona: signature, audio input entitlement and microphone usage description OK');
