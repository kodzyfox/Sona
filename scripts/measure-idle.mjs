// Isolated self-test, synthetic audio, in-memory history. Track both Sona
// processes. RSS sums can count shared pages twice and exclude WebKit services.
import { spawn, execFileSync } from 'node:child_process';
import { once } from 'node:events';
import { createInterface } from 'node:readline';
import { setTimeout as sleep } from 'node:timers/promises';
const app = process.argv[2] ?? 'src-tauri/target/release/bundle/macos/Sona.app';
const child = spawn(app + '/Contents/MacOS/sona', ['--self-test', '--measure-idle'], {
  stdio: ['ignore', 'pipe', 'inherit'],
});
const exit = once(child, 'exit');
let worker,
  unloaded = false,
  restarted = false,
  sampling;
const samples = [],
  idle = [];
function stats(pid) {
  const [cpu, rss, time] = execFileSync('ps', ['-p', String(pid), '-o', '%cpu=,rss=,time='], {
    encoding: 'utf8',
    env: { ...process.env, LC_ALL: 'C' },
    stdio: ['ignore', 'pipe', 'ignore'],
  })
    .trim()
    .split(/\s+/);
  const used = time.split(':').reduce((total, part) => total * 60 + Number(part), 0);
  return { cpu: Number(cpu), used, MiB: Math.round(Number(rss) / 1024) };
}
async function measure() {
  for (let n = 0; n < 14; n++) {
    await sleep(n ? 1000 : 550);
    if (child.exitCode !== null) break;
    const main = stats(child.pid);
    let asr = { cpu: 0, MiB: 0 };
    if (worker)
      try {
        asr = stats(worker);
      } catch {
        continue;
      }
    if (unloaded) idle.push({ time: performance.now(), used: main.used });
    samples.push({
      unloaded,
      mainMiB: main.MiB,
      workerMiB: asr.MiB,
      totalMiB: main.MiB + asr.MiB,
      cpu: +(main.cpu + asr.cpu).toFixed(2),
    });
  }
}
for await (const line of createInterface({ input: child.stdout })) {
  console.log(line);
  if (line.startsWith('TinyASR worker ')) {
    worker = Number(line.split(' ').pop());
    unloaded = false;
  }
  if (line === 'Background idle') sampling = measure();
  if (line === 'TinyASR unloaded') {
    if (!worker) throw Error('Missing worker PID');
    try {
      process.kill(worker, 0);
      throw Error('Worker still running');
    } catch (e) {
      if (e.code !== 'ESRCH') throw e;
    }
    worker = undefined;
    unloaded = true;
  }
  if (line === 'Cold restart passed') restarted = true;
}
await sampling;
console.table(samples);
if (idle.length >= 2) {
  const a = idle[0],
    b = idle.at(-1),
    elapsed = (b.time - a.time) / 1000;
  console.log(
    'After unload, ' +
      elapsed.toFixed(1) +
      ' seconds, main process mean CPU ' +
      ((100 * (b.used - a.used)) / elapsed).toFixed(2) +
      '%',
  );
}
if (
  (await exit)[0] !== 0 ||
  !restarted ||
  !samples.some((s) => s.unloaded) ||
  !samples.some((s) => s.workerMiB > 0)
)
  process.exitCode = 1;
