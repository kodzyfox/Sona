import { createHash } from 'node:crypto';
import { readFile, mkdir, writeFile, rename } from 'node:fs/promises';
import { gunzipSync } from 'node:zlib';

const rev = '8bdecc4d2bdd3eb53f3c7961372f8b102ea86dd0';
const hashes = {
  'en-ru-uk.tzf': '78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69',
  'silero_vad.onnx': 'f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31',
  'tinylid.bin': 'fd4535843d26625a3267b5ca269e145007c62188da718672930bb409653e64bc',
  'tinypar.tpar': '0a1d94dd4580a67ba3a38946ff66681e2640bf02e411604410a12b6103896ac9',
};
const dir = new URL('../src-tauri/models/', import.meta.url);
await mkdir(dir, { recursive: true });
const hash = (data) => createHash('sha256').update(data).digest('hex');
for (const [file, digest] of Object.entries(hashes)) {
  const path = new URL(file, dir);
  const bytes = await readFile(path).catch((e) => {
    if (e.code !== 'ENOENT') throw e;
  });
  if (bytes && hash(bytes) === digest) continue;
  console.log('Downloading', file);
  const response = await fetch(
    `https://raw.githubusercontent.com/dkaraush/tinyasr/${rev}/models/${file}.gz`,
  );
  if (!response.ok) throw new Error(`${file}: HTTP ${response.status}`);
  const model = gunzipSync(await response.arrayBuffer());
  if (hash(model) !== digest) throw new Error('Invalid checksum: ' + file);
  const tmp = new URL(file + '.part', dir);
  await writeFile(tmp, model);
  await rename(tmp, path);
}
console.log('TinyASR · 4 files verified');
