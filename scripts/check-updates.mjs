// Verify the public release without installing it. Uses the app's pinned key.
import { readFileSync } from 'node:fs';
import { createHash, createPublicKey, verify } from 'node:crypto';
import assert from 'node:assert/strict';

const {
  plugins: { updater },
} = JSON.parse(readFileSync('src-tauri/tauri.conf.json'));
const decode = (s) => Buffer.from(s, 'base64');
const key = decode(decode(updater.pubkey).toString().split('\n')[1]);
const publicKey = createPublicKey({
  format: 'der',
  type: 'spki',
  key: Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), key.subarray(10)]),
});
async function get(url) {
  const res = await fetch(url, { signal: AbortSignal.timeout(120000) });
  assert(res.ok, url + ' HTTP ' + res.status);
  return res;
}
const { version, platforms } = await (await get(updater.endpoints[0])).json();
assert.match(version, /^\d+\.\d+\.\d+$/);
const suffixes = { darwin: '.app.tar.gz', windows: '.exe', linux: '.AppImage' };
const required = process.argv.slice(2);
for (const target of new Set([...Object.keys(platforms), ...required])) {
  try {
    assert.match(
      target,
      /^(?:(?:darwin|windows|linux)-(?:aarch64|x86_64)|linux-(?:aarch64|x86_64)-(?:appimage|deb))$/,
    );
    assert(platforms[target], 'missing platform');
    const { url, signature } = platforms[target];
    const suffix = target.endsWith('-deb') ? '.deb' : suffixes[target.split('-')[0]];
    assert.equal(
      url,
      'https://github.com/kodzyfox/Sona/releases/download/v' +
        version +
        '/Sona-' +
        version +
        '-' +
        target.replace(/-(appimage|deb)$/, '') +
        suffix,
    );
    const [, encoded, comment, globalSig] = decode(signature).toString().split(/\r?\n/);
    const sig = decode(encoded);
    assert.equal(sig.subarray(0, 2).toString(), 'ED');
    assert(sig.subarray(2, 10).equals(key.subarray(2, 10)), 'wrong signing key');
    assert(
      comment.startsWith('trusted comment: ') && comment.split('\t').includes('version:' + version),
    );
    const data = Buffer.concat([sig.subarray(10), Buffer.from(comment.slice(17))]);
    assert(verify(null, data, publicKey, decode(globalSig)), 'invalid version signature');
    const hash = createHash('blake2b512');
    for await (const chunk of (await get(url)).body) hash.update(chunk);
    assert(verify(null, hash.digest(), publicKey, sig.subarray(10)), 'invalid asset signature');
    console.log(target, version, 'verified');
  } catch (error) {
    console.error(target, error.message);
    process.exitCode = 1;
  }
}
