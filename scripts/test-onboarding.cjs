// Run after npm run build with Playwright and Chrome. No real settings,
// microphone, personal history or network requests are used.
const { chromium } = require('playwright');
const assert = require('node:assert/strict');
const path = require('node:path');
const output = process.argv[2];
if (output) require('node:fs').mkdirSync(output, { recursive: true });
async function test() {
  const browser = await chromium.launch({ channel: 'chrome', headless: true });
  const errors = [];
  try {
    const p = await browser.newPage({
      locale: 'ru-RU',
      viewport: { width: 820, height: 590 },
      reducedMotion: 'reduce',
    });
    p.on('pageerror', (err) => errors.push(err.message));
    p.setDefaultTimeout(4500);
    const url = 'http://localhost:4082/';
    await p.route('**/*', (route) => {
      const target = new URL(route.request().url());
      if (target.origin !== 'http://localhost:4082' || target.pathname === '/favicon.ico')
        return route.abort();
      return route.fulfill({
        path: path.resolve(
          'dist',
          target.pathname === '/' ? 'index.html' : target.pathname.slice(1),
        ),
      });
    });
    await p.addInitScript(() => {
      const portable = location.search === '?appimage';
      const platform = portable ? 'linux' : location.search.slice(1) || 'macos';
      const live = {
        phase: 'idle',
        text: '',
        note: '',
        seconds: 0,
        level: 0,
        external: false,
        serial: 0,
      };
      const prefs = JSON.parse(localStorage.testPrefs || 'null') || {
        engine: 'tinyasr',
        denoise: false,
        smartNumbers: false,
        techTerms: false,
        onboarded: false,
        microphone: '',
        language: 'en',
        shortcut: platform === 'macos' ? 'Fn' : 'Ctrl+Shift+Space',
        hold: true,
        history: true,
        paste: true,
        terms: [],
        autoStop: 0,
        cleanText: true,
        voiceLayout: false,
        palette: 'coral',
        glow: true,
        sounds: false,
        panelSize: 100,
        panelAlpha: 100,
      };
      const state = {
        prefs,
        live,
        platform,
        installed: {},
        autostart: false,
        access: false,
        scoped: true,
        fullAccess: false,
        backup: true,
        shortcutError: '',
        wayland: platform === 'linux',
        toggleCommand: portable ? "'/home/user/My Apps/Sona.AppImage' --toggle" : null,
        microphoneStatus: 'denied',
      };
      let callbacks = [],
        session,
        cancel;
      window.calls = [];
      window.__TAURI_INTERNALS__ = {
        transformCallback(fn) {
          return callbacks.push(fn) - 1;
        },
        unregisterCallback() {},
        invoke: async (cmd, p) => {
          window.calls.push(cmd);
          if (cmd === 'copy_text') window.copiedCommand = p.text;
          if (cmd === 'plugin:event|listen' && p.event === 'session')
            session = callbacks[p.handler];
          if (cmd.includes('version')) return '1.2.0';
          if (cmd === 'snapshot') return structuredClone(state);
          if (cmd === 'history') return [];
          if (cmd === 'microphones') return ['Built-in Mic', 'USB'];
          if (cmd === 'save_preferences') {
            if (window.failSave) throw 'Test save error';
            state.prefs = JSON.parse(JSON.stringify(p.prefs));
            localStorage.testPrefs = JSON.stringify(state.prefs);
          }
          if (cmd === 'install_pack') {
            if (p.id !== 'fr-de') throw 'Unexpected pack';
            if (window.failPack) throw 'Network failure';
            callbacks[p.progress.id]({ index: 0, message: 42 });
            if (window.pausePack)
              await new Promise((_, reject) => {
                cancel = () => reject('Загрузка отменена.');
              });
            state.installed = { 'fr-de': 34567890 };
            return state.installed;
          }
          if (cmd === 'cancel_pack') cancel();
          if (cmd === 'record') {
            const trial = p.cmd === 'trial';
            Object.assign(live, {
              trial: true,
              phase: trial ? 'recording' : 'idle',
              serial: live.serial + Number(trial),
              text: trial ? '' : 'Test speech',
            });
            session({ payload: { ...live } });
          }
          return null;
        },
      };
    });
    const d = p.locator('dialog.welcome[open]');
    const next = d.locator(':scope > .dialog-actions .primary');
    const lang = () => p.evaluate(() => document.documentElement.lang);
    const prefs = () => p.evaluate(() => JSON.parse(localStorage.testPrefs));
    async function step(i) {
      await d
        .locator('header span')
        .filter({ hasText: new RegExp(' ' + i + ' ') })
        .waitFor();
      if ((await lang()) === 'en')
        assert.doesNotMatch((await d.innerText()).replace('Русский', ''), /[А-Яа-яЁё]/);
      assert(
        await d.evaluate((el) => el.scrollWidth <= el.clientWidth + 1),
        'dialog horizontal overflow',
      );
      if (output) await d.screenshot({ path: path.join(output, (await lang()) + i + '.png') });
    }
    await p.goto(url);
    await step(1);
    assert.equal(await lang(), 'en');
    assert.equal(await d.locator('h1').innerText(), 'Welcome to Sona');
    await d.locator('[lang=ru]').click();
    assert.equal(await lang(), 'ru');
    await next.click();
    await step(2);
    await d
      .locator('.choices button')
      .filter({ hasText: /^Русский/ })
      .click();
    assert.equal((await prefs()).language, 'ru');
    await d.locator('.secondary').click();
    await step(1);
    await d.locator('[lang=en]').click();
    await next.click();
    await step(2);
    assert.equal((await prefs()).language, 'ru');
    const search = d.locator('input[type=search]');
    await search.fill('french');
    const pack = d.locator('.choices button').filter({ hasText: 'French' });
    await p.evaluate(() => (window.failPack = true));
    await pack.click();
    await d.getByText('Network failure').waitFor();
    await p.evaluate(() => {
      window.failPack = false;
      window.pausePack = true;
    });
    await pack.click();
    await d.getByText('42%').waitFor();
    assert(await next.isDisabled());
    await d.locator('.downloading button').click();
    await d.getByText('Download canceled.').waitFor();
    assert.equal((await prefs()).language, 'ru');
    await p.evaluate(() => (window.pausePack = false));
    await pack.click();
    await d.locator('.choices button[aria-pressed=true]').filter({ hasText: 'French' }).waitFor();
    assert.equal((await prefs()).language, 'fr');
    await next.click();
    await step(3);
    await d.locator('.pick-trigger').first().click();
    await d.getByRole('menuitemradio').nth(1).click();
    assert.equal((await prefs()).shortcut, 'Alt+Shift+Space');
    await next.click();
    await step(4);
    assert.equal(await d.locator('.colors button').count(), 10);
    await p.evaluate(() => (window.failSave = true));
    await d.locator('.colors button').nth(2).click();
    await d.getByText('Test save error').waitFor();
    await p.evaluate(() => (window.failSave = false));
    await d.locator('.colors button').nth(2).click();
    assert.equal((await prefs()).palette, 'mint');
    await next.click();
    await step(5);
    await d.getByText('Open microphone settings').waitFor();
    await d.locator('.pick-trigger').click();
    await d.getByRole('menuitemradio', { name: 'USB' }).click();
    await d.locator('button.trial').click();
    assert(await next.isDisabled());
    await d.locator('button.stop').click();
    await d.getByText('Test speech').waitFor();
    await next.click();
    await d.waitFor({ state: 'hidden' });
    assert((await prefs()).onboarded);
    assert.equal((await prefs()).microphone, 'USB');
    await p.reload();
    await p.waitForFunction(() => window.calls.includes('history'));
    assert.equal(await d.count(), 0);
    assert.equal(await lang(), 'en');
    await p.evaluate(() => localStorage.removeItem('sona.uiLanguage'));
    await p.reload();
    await p.waitForFunction(() => document.documentElement.lang === 'ru');
    assert.equal(await d.count(), 0);
    console.log(
      'macOS UI: five steps, locale, pack, cancel/retry, shortcut, palette, trial, reload and migration OK',
    );
    await p.evaluate(() => localStorage.clear());
    await p.goto(url);
    await d.locator('[lang=ru]').click();
    await p.reload();
    await step(1);
    assert.equal(await lang(), 'ru');
    await next.click();
    await d
      .locator('.choices button')
      .filter({ hasText: /^Русский/ })
      .click();
    await next.click();
    await step(3);
    await d.locator('summary').first().click();
    await d.getByText('Проверить доступ').waitFor();
    await d.locator('summary').first().click();
    await d.locator('.pick-trigger').first().click();
    await d.getByRole('menuitemradio').last().click();
    const editor = d.locator('dialog[open]');
    await editor.waitFor();
    await p.keyboard.press('Control+Alt+KeyK');
    await editor.locator('.primary').click();
    await editor.waitFor({ state: 'hidden' });
    assert.equal((await prefs()).shortcut, 'Ctrl+Alt+K');
    await next.click();
    await step(4);
    await next.click();
    await step(5);
    await next.click();
    await p.reload();
    await p.waitForFunction(() => window.calls.includes('history'));
    assert.equal(await lang(), 'ru');
    assert.equal(await d.count(), 0);
    console.log('Russian wizard, custom shortcut and saved language OK');
    for (const os of ['windows', 'linux', 'appimage']) {
      await p.evaluate(() => localStorage.clear());
      await p.goto(url + '?' + os);
      await d.waitFor();
      await next.click();
      await next.click();
      if (os === 'windows') {
        await d.locator('.pick-trigger').click();
        await d.getByRole('menuitemradio').first().click();
        assert.equal((await prefs()).shortcut, 'ControlRight');
      } else {
        const command = os === 'linux' ? 'sona --toggle' : "'/home/user/My Apps/Sona.AppImage' --toggle";
        assert.equal(await d.locator('code').innerText(), command);
        await d.locator('button.copy').click();
        assert.equal(await p.evaluate(() => window.copiedCommand), command);
      }
      await d.locator(':scope > .dialog-actions .plain').click();
      await d.waitFor({ state: 'hidden' });
      assert((await prefs()).onboarded);
      assert(
        !(await p.evaluate(() =>
          window.calls.some((c) => ['install_pack', 'record', 'open_access'].includes(c)),
        )),
      );
      console.log(os + ' UI: shortcut and skip without downloads/permissions OK');
    }
    assert.deepEqual(errors, []);
  } finally {
    if (errors.length) console.error(errors);
    await browser.close();
  }
}
test().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
