import { existsSync } from 'node:fs';
import { delimiter, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
const env = { ...process.env };
if (existsSync('.local/cargo/bin')) {
  env.CARGO_HOME = resolve('.local/cargo');
  env.RUSTUP_HOME = resolve('.local/rustup');
  env.PATH = resolve('.local/cargo/bin') + delimiter + env.PATH;
}
const args = process.argv.slice(2);
if (['build', 'dev'].includes(args[0])) await import('./models.mjs');
const child = spawnSync(process.execPath, ['node_modules/@tauri-apps/cli/tauri.js', ...args], {
  env,
  stdio: 'inherit',
});
if (child.error) throw child.error;
process.exitCode = child.status ?? 1;
