// Explicit, headed macOS integration test. Replaces the clipboard with a fixed
// string. Only runs against a new Brave process and the local fixture.
const assert = require('node:assert/strict');
const { chromium } = require('playwright');
const { randomUUID } = require('node:crypto');
const { execFileSync } = require('node:child_process');
const { pathToFileURL } = require('node:url');
const path = require('node:path');
const fs = require('node:fs');
const os = require('node:os');

async function test() {
  assert(process.argv.includes('--replace-clipboard'), 'Pass --replace-clipboard to run this test');
  const app = path.resolve(process.argv[2]);
  const server = await chromium.launchServer({
    executablePath: process.argv.includes('--chrome')
      ? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'
      : '/Applications/Brave Browser.app/Contents/MacOS/Brave Browser',
    headless: false,
    args: ['--no-first-run', '--disable-background-networking'],
  });
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'sona-paste-'));
  try {
    const browser = await chromium.connect(server.wsEndpoint());
    const page = await browser.newPage();
    await page.route(/^https?:/, (route) => route.abort());
    await page.goto(pathToFileURL(path.resolve(__dirname, 'check-browser.html')).href);
    const pid = server.process().pid;
    let passed = 0;
    const fields = ['textarea', '[contenteditable]', 'input'];
    if (process.argv.includes('--message-first')) fields.reverse();
    for (const selector of fields) {
      const token = randomUUID().replaceAll('-', '');
      await page.evaluate((id) => {
        document.title = 'Sona Paste Test ' + id;
      }, token);
      await page.bringToFront();
      const field = page.locator(selector);
      await field.click();
      await field.evaluate((e) => {
        e.dataset.pastes = '0';
        e.addEventListener(
          'paste',
          () => (e.dataset.pastes = String(Number(e.dataset.pastes) + 1)),
        );
      });
      if (selector === 'input') {
        await field.fill('A … B');
        await field.evaluate((e) => e.setSelectionRange(2, 3));
      }
      await page.waitForTimeout(800);
      assert(await field.evaluate((e) => e === document.activeElement));
      const log = path.join(dir, token + '.log');
      execFileSync(
        '/usr/bin/open',
        [
          '-n',
          '-g',
          '-W',
          '--stdout',
          log,
          app,
          '--args',
          '--test-brave-paste',
          String(pid),
          token,
        ],
        { timeout: 10000 },
      );
      await page.waitForTimeout(900);
      const result = await field.evaluate((e) => ({
        ok:
          (e.value ?? e.textContent) ===
          (e.tagName === 'INPUT' ? 'A Проверка Sona B' : 'Проверка Sona'),
        once: e.dataset.pastes === '1',
        paste: e.nextElementSibling.textContent.includes('буфер'),
      }));
      console.log(selector, fs.readFileSync(log, 'utf8').trim(), result);
      if (result.ok && result.paste && result.once) passed++;
    }
    assert.equal(passed, fields.length);
  } finally {
    await server.close();
    fs.rmSync(dir, { recursive: true, force: true });
  }
}
test().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
