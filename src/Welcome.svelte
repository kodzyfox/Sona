<script lang="ts">
  import { onMount, tick, type Snippet } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { ArrowRight, Check, Mic, ShieldCheck } from '@lucide/svelte';
  import { tr, ui, chooseLanguage } from './locale.svelte';
  import { holdOnly, initial, record, type Prefs, type Live } from './data';
  import { languages, type Installed } from './languages';
  import { palettes } from './palettes';
  import Pill from './Pill.svelte';
  import Picker from './Picker.svelte';
  import SetupLanguages from './SetupLanguages.svelte';
  import logo from './icon.svg';

  let {
    live,
    prefs,
    active,
    saving,
    finish,
    installed = $bindable(),
    save,
    hotkey,
    permissions,
    needsAccess,
    settingsRecovered,
    wayland,
    micStatus,
    mics,
    microphones,
    deviceError,
  }: {
    live: Live;
    prefs: Prefs;
    active: boolean;
    saving: boolean;
    finish: () => Promise<void>;
    installed: Installed;
    save: (prefs: Partial<Prefs>) => Promise<void>;
    hotkey: Snippet;
    permissions: Snippet;
    needsAccess: boolean;
    settingsRecovered: boolean;
    wayland: boolean;
    micStatus: string;
    mics: { value: string; name: string }[];
    microphones: () => void;
    deviceError: string;
  } = $props();

  let modal: HTMLDialogElement, heading: HTMLHeadingElement;
  let step = $state(0),
    error = $state(''),
    trying = $state(false),
    installing = $state(false),
    starting = $state(false);
  const blocked = $derived(active || saving || installing || starting);
  const titles = $derived([
    tr('Добро пожаловать в Sona'),
    tr('На каком языке ты говоришь?'),
    tr('Клавиши для диктовки'),
    tr('Выбери оформление'),
    tr('Проверь микрофон'),
  ]);
  const last = $derived(step === titles.length - 1);
  onMount(() => {
    modal.showModal();
    heading.focus();
  });
  async function run(action: () => Promise<unknown>) {
    error = '';
    try {
      await action();
    } catch (e) {
      error = tr(String(e));
    }
  }
  async function move(next: number) {
    if (blocked) return;
    if (next >= titles.length) return run(finish);
    error = '';
    step = next;
    await tick();
    modal.scrollTop = 0;
    heading.focus({ preventScroll: true });
  }
  async function test() {
    if (blocked || live.phase !== 'idle') return;
    trying = true;
    starting = true;
    try {
      await run(() => record('trial'));
    } finally {
      starting = false;
    }
  }
  function escape(e: Event) {
    e.preventDefault();
    if (document.querySelectorAll('dialog[open]').length > 1) return;
    if (active && live.trial) void run(() => record('cancel'));
    else if (!blocked && step > 0) void move(step - 1);
    else if (prefs.onboarded && !blocked) void run(finish);
  }
</script>

<dialog class="welcome" bind:this={modal} aria-labelledby="welcome-title" oncancel={escape}>
  <header>
    <img alt="" src={logo} width="36" height="36" /><strong>Sona</strong>
    <span>{tr('Шаг')} {step + 1} {tr('из')} {titles.length}</span>
    <div class="steps" aria-hidden="true">
      {#each titles as _, i}<i class={{ marked: i <= step }}></i>{/each}
    </div>
  </header>
  <h1 id="welcome-title" tabindex="-1" bind:this={heading}>{titles[step]}</h1>
  {#key step}
    <div class="step-content">
      {#if step === 0}
        {#if settingsRecovered && !prefs.onboarded}<p role="alert">
            {tr(
              'Не удалось прочитать настройки. Sona сохранила их копию и отключила запись истории и автоматическую вставку. Включить их можно в настройках.',
            )}
          </p>{/if}
        <p>{tr('Выбери язык интерфейса. Язык диктовки настроим дальше.')}</p>
        <div class="languages" role="group" aria-label={tr('Язык интерфейса')}>
          {#each [['en', 'English'], ['ru', 'Русский']] as [code, name]}
            <button
              lang={code}
              aria-pressed={ui.language === code}
              onclick={() => chooseLanguage(code)}
            >
              <b>{code.toUpperCase()}</b>{name}
              {#if ui.language === code}<Check size={18} />{/if}
            </button>
          {/each}
        </div>
        <p class="privacy"><ShieldCheck size={17} />{tr('Речь обрабатывается на устройстве.')}</p>
      {:else if step === 1}
        <p>
          {tr(
            'Английский, русский и украинский уже доступны. Выбери другой язык, чтобы скачать и включить его пакет.',
          )}
        </p>
        <SetupLanguages
          bind:installed
          bind:busy={installing}
          {prefs}
          {save}
          disabled={active || saving}
        />
      {:else if step === 2}
        {#if !wayland}
          <p>
            {tr('Поставь курсор в поле ввода и')}
            {prefs.hold || holdOnly(prefs.shortcut)
              ? tr('удерживай выбранные клавиши во время диктовки.')
              : tr('нажми сочетание, чтобы начать запись. Повторное нажатие её завершит.')}
          </p>
        {/if}
        {@render hotkey()}
        {#if needsAccess}
          <p class="privacy">
            {tr(
              'Для автоматической вставки разреши Sona доступ к нужным приложениям. Без разрешения текст останется в буфере обмена.',
            )}
          </p>
          <details class="permission-setup">
            <summary>{tr('Настроить вставку')} · macOS</summary>
            {@render permissions()}
          </details>
        {:else}
          <p class="privacy">
            {prefs.paste && !wayland
              ? tr(
                  'После остановки диктовки текст появится в активном поле. Если вставка недоступна, Sona скопирует текст.',
                )
              : tr('Результат можно будет вставить из буфера обмена.')}
          </p>
        {/if}
      {:else if step === 3}
        <div class="preview" inert>
          <Pill
            sample
            preview
            live={{ ...initial, phase: 'recording', seconds: 3, glow: prefs.glow }}
          />
        </div>
        <div class="colors" role="group" aria-label={tr('Цветовая палитра')}>
          {#each palettes as p}
            <button
              disabled={blocked}
              aria-pressed={prefs.palette === p.id}
              onclick={() => run(() => save({ palette: p.id }))}
            >
              <span class="swatch" style:background={p.accent}
                ><i style:background={p.secondary}></i></span
              >
              {p.name}
              {#if prefs.palette === p.id}<Check size={15} />{/if}
            </button>
          {/each}
        </div>
      {:else}
        <p>
          {tr(
            'Нажми на микрофон и скажи пару слов. Заверши запись квадратной кнопкой. Проба длится до 20 секунд и не попадёт в историю.',
          )}
        </p>
        <div class="option">
          <strong>{tr('Микрофон')}</strong>
          <Picker
            label={tr('Микрофон')}
            options={mics}
            value={prefs.microphone}
            disabled={blocked}
            refresh={microphones}
            choose={(microphone) => run(() => save({ microphone }))}><Mic size={16} /></Picker
          >
        </div>
        {#if deviceError}<p class="error">{deviceError}</p>{/if}
        {#if micStatus === 'denied'}
          <button
            class="link"
            onclick={() => run(() => invoke('open_access', { microphone: true }))}
            >{tr('Открыть настройки микрофона')}</button
          >
        {/if}
        <div class="option"><strong>{tr('Язык речи')}</strong>{languages[prefs.language]}</div>
        <div class="preview">
          {#if live.phase === 'idle' || (live.trial && active)}
            <Pill preview live={{ ...live, glow: prefs.glow }} start={test} />
          {:else if live.phase === 'failed'}<span>{tr(live.note)}</span>
          {:else}<span
              >{live.phase === 'loading'
                ? tr('Загрузка модели…')
                : tr('Заверши текущую диктовку.')}</span
            >{/if}
        </div>
        {#if trying && live.trial}
          <p class="trial-output" role="status">
            {live.text || tr(live.note) || (active ? tr('Слушаю…') : tr('Попробуй ещё раз.'))}
          </p>
        {/if}
      {/if}
    </div>
  {/key}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="dialog-actions">
    {#if !last}
      <button class="plain" disabled={blocked} onclick={() => move(titles.length)}
        >{prefs.onboarded ? tr('Закрыть') : tr('Пропустить')}</button
      >
    {/if}
    {#if step > 0}<button class="secondary" disabled={blocked} onclick={() => move(step - 1)}
        >{tr('Назад')}</button
      >{/if}
    <button class="primary" disabled={blocked} onclick={() => move(step + 1)}>
      {#if last}{tr('Готово')} <Check size={16} />{:else}{tr('Далее')} <ArrowRight size={15} />{/if}
    </button>
  </div>
</dialog>

<style>
  .welcome {
    width: min(528px, 94%);
    max-height: 94vh;
    padding: 24px 28px;
    overflow: auto;
    scrollbar-width: thin;
  }
  header,
  .steps,
  .privacy,
  .languages button,
  .colors button {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  header strong {
    font-size: 19px;
    letter-spacing: -0.04em;
  }
  header span {
    margin-left: auto;
    font-size: 12px;
    color: var(--muted);
  }
  .steps {
    gap: 4px;
  }
  .steps i {
    width: 15px;
    height: 4px;
    border-radius: 4px;
    background: var(--edge);
  }
  .steps .marked {
    background: var(--accent);
  }
  h1 {
    margin-top: 20px;
    letter-spacing: -0.036em;
    font-size: 25px;
    line-height: 1.2;
    outline: none;
  }
  p {
    margin: 9px 0 16px;
  }
  .privacy {
    font-size: 13px;
    margin: 17px 0 0;
    color: var(--muted);
  }
  .permission-setup > summary {
    color: var(--accent);
    cursor: pointer;
    font-size: 13px;
    font-weight: 500;
    padding: 8px 0;
  }
  .privacy :global(svg) {
    color: var(--accent);
  }
  .languages,
  .colors {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }
  .languages button,
  .colors button {
    font-weight: 500;
    text-align: left;
    padding: 10px 12px;
    border: 1px solid transparent;
    border-radius: 11px;
    background: var(--raised);
  }
  .languages button:hover,
  .colors button:hover {
    background: var(--hover);
  }
  .languages button[aria-pressed='true'],
  .colors button[aria-pressed='true'] {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 10%, var(--panel));
  }
  .languages :global(svg),
  .colors :global(svg) {
    margin-left: auto;
    color: var(--accent);
  }
  .languages button {
    min-height: 70px;
    font-size: 15px;
    gap: 12px;
  }
  .languages b {
    font-size: 12px;
    letter-spacing: 0.04em;
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    background: var(--canvas);
    border-radius: 8px;
    color: var(--soft);
  }
  .colors button {
    font-size: 13px;
    min-height: 41px;
  }
  .swatch {
    flex: none;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    overflow: hidden;
  }
  .swatch i {
    display: block;
    width: 50%;
    height: 100%;
    margin-left: auto;
  }
  .preview {
    margin: 16px 0 12px;
    min-height: 98px;
    background: var(--canvas);
    border: 1px solid var(--line);
    border-radius: 13px;
    display: grid;
    place-items: center;
    text-align: center;
    overflow: hidden;
  }
  .trial-output {
    max-height: 76px;
    overflow: auto;
    text-align: center;
    user-select: text;
  }
  .dialog-actions {
    margin-top: 23px;
  }
  .dialog-actions .plain {
    margin-right: auto;
    margin-left: -7px;
  }
  @media (prefers-reduced-motion: no-preference) {
    .step-content {
      animation: appear 0.18s ease-out;
    }
  }
  @keyframes appear {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
</style>
