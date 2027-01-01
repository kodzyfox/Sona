// Stage signed Tauri bundles locally. Publishing is a separate, explicit step.
import { readFileSync, writeFileSync, mkdirSync, copyFileSync } from 'node:fs';
import { join } from 'node:path';

const config = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8'));
const { version } = config;
const directory = join('src-tauri', 'target', 'updates', 'v' + version);
const platforms = {};
const args = process.argv.slice(2);
if (!args.length || args.length % 2)
  throw new Error('Expected pairs: <target-arch> <signed package path>');
const publicKey = Buffer.from(config.plugins.updater.pubkey, 'base64').toString().split('\n')[1];
const keyId = (encoded) => Buffer.from(encoded, 'base64').subarray(2, 10);
for (let i = 0; i < args.length; i += 2) {
  const target = args[i],
    file = args[i + 1];
  if (
    !/^(?:(?:darwin|windows|linux)-(?:aarch64|x86_64)|linux-(?:aarch64|x86_64)-(?:appimage|deb))$/.test(
      target,
    ) ||
    platforms[target]
  )
    throw new Error('Invalid or duplicate target: ' + target);
  const suffix = target.endsWith('-deb')
    ? '.deb'
    : { darwin: '.app.tar.gz', windows: '.exe', linux: '.AppImage' }[target.split('-')[0]];
  if (!file.endsWith(suffix)) throw new Error('Expected ' + suffix + ' for ' + target);
  const signature = readFileSync(file + '.sig', 'utf8').trim();
  const [, encoded, comment] = Buffer.from(signature, 'base64').toString().split('\n');
  if (
    !comment?.split('\t').includes('version:' + version) ||
    !keyId(publicKey).equals(keyId(encoded))
  ) {
    throw new Error('Unexpected signing key or version in ' + file + '.sig');
  }
  mkdirSync(directory, { recursive: true });
  const name = 'Sona-' + version + '-' + target.replace(/-(appimage|deb)$/, '') + suffix;
  if (Object.values(platforms).some((entry) => entry.url.endsWith('/' + name)))
    throw new Error('Duplicate bundle filename: ' + name);
  copyFileSync(file, join(directory, name));
  platforms[target] = {
    signature,
    url: 'https://github.com/kodzyfox/Sona/releases/download/v' + version + '/' + name,
  };
}
writeFileSync(
  join(directory, 'latest.json'),
  JSON.stringify({ version, platforms }, null, 2) + '\n',
);
console.log(directory);
