<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { onMount, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import {
    History,
    BookOpen,
    Settings2,
    PanelLeft,
    Globe2,
    Mic,
    Plus,
    ChevronRight,
    Search,
    Copy,
    Trash2,
    Check,
    LoaderCircle,
    X,
    Pencil,
    ShieldCheck,
    CircleAlert,
    ArrowRight,
    AudioLines,
    CornerDownLeft,
    RotateCcw,
    FileAudio,
    ChartNoAxesColumn,
  } from '@lucide/svelte';
  import { decodeFile } from './import';
  import Palettes from './Palettes.svelte';
  import { applyPalette, paletteFor } from './palettes';
  import Wave from './Wave.svelte';
  import Picker from './Picker.svelte';
  import Stats from './Stats.svelte';
  import Welcome from './Welcome.svelte';
  import Access from './Access.svelte';
  import Shortcuts from './Shortcuts.svelte';
  import logo from './icon.svg';
  import {
    initial,
    subscribe,
    record,
    snapshot,
    shortcuts,
    day,
    clock,
    duration,
    type Live,
    type Prefs,
    type Entry,
  } from './data';
  const pages = [
    { name: 'Диктовка', icon: AudioLines, key: '1' },
    { name: 'История', icon: History, key: '2' },
    { name: 'Словарь', icon: BookOpen, key: '3' },
    { name: 'Настройки', icon: Settings2, key: ',' },
    { name: 'Статистика', icon: ChartNoAxesColumn, key: '4' },
  ];
  import Languages from './Languages.svelte';
  import { languages, installedCodes, type Installed } from './languages';
  let installed = $state<Installed>({});
  let manager: Languages;
  const codes = $derived(installedCodes(installed));
  const optionsFor = (values: string[]) =>
    values.map((value) => ({ value, name: languages[value] || value }));
  let scope = $state('');
  const phaseLabel: Record<Live['phase'], string> = {
    loading: 'Загрузка модели…',
    failed: 'Ошибка загрузки',
    idle: 'Начать диктовку',
    starting: 'Подключение микрофона…',
    recording: 'Слушаю',
    importing: 'Расшифровка файла',
    finishing: 'Распознавание…',
  };
  let live = $state<Live>(initial);
  let page = $state(0),
    reduced = $state(false),
    selfTest = $state(false);
  let content: HTMLElement, dialog: HTMLDialogElement, searchBox: HTMLInputElement;
  let transcript = $state<HTMLDivElement>();
  let prefs = $state<Prefs>({
    favorites: [],
    autoLanguages: [],
    mixedLanguages: ['ru', 'en'],
    sounds: true,
    glow: true,
    palette: paletteFor().id,
    onboarded: false,
    microphone: '',
    language: 'ru',
    hold: true,
    shortcut: shortcuts[0],
    history: true,
    paste: true,
    cleanText: true,
    voiceLayout: false,
    autoStop: 0,
    terms: [],
  });
  const langOptions = $derived([
    { name: 'Добавить языки…', value: 'catalog' },
    ...optionsFor([...new Set([...prefs.favorites, 'auto', 'mixed', ...codes])]),
  ]);
  const theme = $derived(paletteFor(prefs.palette));
  $effect(() => applyPalette(theme));
  let platform = $state(''),
    wayland = $state(false),
    access = $state(true),
    full = $state(false),
    scoped = $state(false),
    autostart = $state(false),
    shortcutError = $state('');
  let backup = $state(false);

  let welcome = $state(false);
  async function finishWelcome() {
    if (!prefs.onboarded) await update({ onboarded: true });
    welcome = false;
  }
  let audioInput = $state<HTMLInputElement>();
  let decoding = $state<AbortController | null>(null);
  let importing = $derived(
    !!decoding || live.phase === 'importing' || (live.phase === 'finishing' && !!live.total),
  );
  let busy = $derived(
    importing || ['starting', 'finishing', 'loading', 'failed'].includes(live.phase),
  );
  let active = $derived(importing || ['recording', 'starting', 'finishing'].includes(live.phase));
  let viewingOriginal = $state(false),
    compare = $state(false);
  const resultText = $derived(
    viewingOriginal && !active && live.original ? live.original : live.text,
  );
  let mac = $derived(platform === 'macos');
  const localFn = $derived(mac && prefs.shortcut === 'Fn' && !full);
  const shownShortcut = $derived(localFn && backup ? shortcuts[0] : prefs.shortcut);
  let devices = $state<string[]>([]),
    deviceError = $state('');
  const mics = $derived([
    { name: 'Системный микрофон', value: '' },
    ...devices.map((value) => ({ value, name: value })),
    ...(prefs.microphone && !devices.includes(prefs.microphone)
      ? [{ value: prefs.microphone, name: prefs.microphone + ' (недоступен)' }]
      : []),
  ]);
  let entries = $state<Entry[]>([]),
    historyReady = $state(false),
    historyError = $state('');
  let search = $state(''),
    filter = $state(''),
    limit = $state(40);
  let query = $derived(search.trim().toLocaleLowerCase());
  let results = $derived(
    entries.filter(
      (e) => (!filter || e.language === filter) && e.text.toLocaleLowerCase().includes(query),
    ),
  );
  const visible = $derived(results.slice(0, limit));
  const terms = $derived(
    prefs.terms
      .map((t, index) => ({ ...t, index }))
      .filter((t) => [t.spoken, t.written].some((v) => v.toLowerCase().includes(query))),
  );
  let dismissed = $state(-1),
    unsaved = $state(false),
    follow = $state(true);
  let toast = $state(''),
    copied = $state<number | null>(null),
    saving = $state(false);
  let toastTimer: ReturnType<typeof setTimeout>, copyTimer: ReturnType<typeof setTimeout>;
  type Mode = 'term' | 'edit' | 'delete' | 'clear' | 'forget';
  let mode = $state<Mode>('term'),
    termIndex = $state(-1),
    target = $state<Entry | null>(null);
  let validation = $state(''),
    spoken = $state(''),
    written = $state(''),
    draft = $state(''),
    submitting = $state(false);
  const title = $derived(
    {
      term: termIndex < 0 ? 'Добавить слово' : 'Изменить слово',
      edit: 'Изменить текст',
      delete: 'Удалить диктовку?',
      clear: 'Очистить историю?',
      forget: 'Удалить правило?',
    }[mode],
  );
  const destructive = $derived(['clear', 'forget', 'delete'].includes(mode));
  let probeStarted = false;
  $effect(() => {
    if (!selfTest || live.phase !== 'idle' || !content.querySelector('.mic')) return;
    if (!probeStarted) {
      probeStarted = true;
      import('./probe')
        .then(({ probeFile }) => probeFile())
        .catch((e) => invoke('ui_ready', { component: 'audio-error ' + String(e) }));
    } else if (live.serial > 0) {
      const ok = live.seconds === 1 && live.note === 'Речь не распознана' && live.text === '';
      invoke('ui_ready', {
        component: ok ? 'main' : 'audio-error ' + live.seconds + ' ' + live.note,
      });
    }
  });
  $effect(() => {
    if (active && live.text && transcript && follow) transcript.scrollTop = transcript.scrollHeight;
  });
  function notify(s: unknown) {
    toast = String(s);
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = ''), 3800);
  }
  async function importFile() {
    if (!audioInput) return;
    const file = audioInput.files?.[0];
    audioInput.value = '';
    if (!file || active || busy) return;
    const controller = new AbortController();
    decoding = controller;
    try {
      const pcm = await decodeFile(file, controller.signal);
      if (!controller.signal.aborted) {
        await invoke('import_audio', pcm);
      }
    } catch (e) {
      if (!controller.signal.aborted) notify(e instanceof Error ? e.message : e);
    } finally {
      if (decoding === controller) decoding = null;
    }
  }
  function cancel() {
    if (decoding && live.phase === 'idle') {
      decoding.abort();
      decoding = null;
    } else void record('cancel').catch(notify);
  }
  async function refreshHistory() {
    try {
      entries = await invoke<Entry[]>('history');
      historyError = '';
    } catch (e) {
      historyError = String(e);
    } finally {
      historyReady = true;
    }
  }
  async function microphones() {
    try {
      devices = await invoke<string[]>('microphones');
      deviceError = '';
    } catch (e) {
      deviceError = 'Не удалось получить список микрофонов. ' + String(e);
    }
  }
  function receive(s: Live) {
    const finished = s.phase === 'idle' && s.serial > 0 && live.phase !== 'idle';
    if (s.phase === 'starting' || (s.phase === 'importing' && s.serial !== live.serial)) {
      if (s.phase === 'starting') decoding?.abort();
      decoding = null;
      viewingOriginal = false;
      follow = true;
      unsaved = false;
      if (page === 0) content.scrollTop = 0;
    }
    live = s;
    if (finished && !s.trial) {
      if (s.note && (!s.external || !s.text)) notify(s.note);
      unsaved = !!s.text && (!prefs.history || s.note.includes('Не удалось сохранить'));
      if (s.text && prefs.history) void refreshHistory();
    }
  }
  function applyAccess(s: Awaited<ReturnType<typeof snapshot>>) {
    access = s.access;
    full = s.fullAccess;
    scoped = s.scoped;
    backup = s.backup;
  }
  async function refreshAccess() {
    applyAccess(await snapshot());
  }
  async function load() {
    const s = await snapshot();
    platform = s.platform;
    wayland = s.wayland;
    applyAccess(s);
    autostart = s.autostart;
    shortcutError = s.shortcutError;
    installed = s.installed ?? {};
    prefs = {
      ...s.prefs,
      favorites: s.prefs.favorites ?? [],
      autoLanguages: s.prefs.autoLanguages ?? [],
      mixedLanguages: s.prefs.mixedLanguages ?? ['ru', 'en'],
    };
    live = s.live;
    if (!s.selfTest) void microphones();
    await refreshHistory();
    unsaved = !s.live.trial && !!s.live.text && !prefs.history;
    selfTest = s.selfTest;
    welcome = !s.selfTest && !s.prefs.onboarded;
  }
  onMount(() => {
    reduced = localStorage.getItem('sona.collapsed') === 'yes';
    const settingsOff = listen('show-settings', () => {
      if (!document.querySelector('dialog[open]')) go(3);
    });
    const off = subscribe(receive);
    off.then(load).catch((e) => {
      live = { ...initial, phase: 'failed', note: String(e) };
    });
    const focus = () =>
      snapshot()
        .then((s) => {
          applyAccess(s);
          if (!s.selfTest) void microphones();
        })
        .catch(notify);
    window.addEventListener('focus', focus);
    return () => {
      settingsOff.then((f) => f());
      off.then((f) => f());
      window.removeEventListener('focus', focus);
      clearTimeout(toastTimer);
      clearTimeout(copyTimer);
    };
  });
  function collapse() {
    reduced = !reduced;
    localStorage.setItem('sona.collapsed', reduced ? 'yes' : 'no');
  }
  async function update(change: Partial<Prefs>) {
    const value = { ...prefs, ...change };
    saving = true;
    try {
      await invoke('save_preferences', { prefs: value });
      prefs = value;
      if (change.shortcut) {
        shortcutError = '';
        backup = change.shortcut === 'Fn' && (await snapshot()).backup;
      }
    } finally {
      saving = false;
    }
  }
  function setPref(change: Partial<Prefs>) {
    return update(change).catch(notify);
  }
  async function startup() {
    saving = true;
    try {
      await invoke('set_autostart', { enabled: !autostart });
      autostart = !autostart;
    } catch (e) {
      notify(e);
    } finally {
      saving = false;
    }
  }
  function go(i: number) {
    page = i;
    search = '';
    filter = '';
    limit = 40;
    content.scrollTop = 0;
    if (i === 3) void microphones();
  }
  async function setupPaste() {
    go(3);
    await tick();
    const section = document.getElementById('paste-settings');
    section?.scrollIntoView({ block: 'center' });
    section
      ?.querySelector<HTMLButtonElement>('.permissions button, [role="switch"]')
      ?.focus({ preventScroll: true });
  }
  async function keydown(e: KeyboardEvent) {
    if (e.defaultPrevented || document.querySelector('dialog[open]')) return;
    if (e.key === 'Escape') {
      if (active) cancel();
      else if (search) search = '';
      return;
    }
    if (!((mac ? e.metaKey : e.ctrlKey) && !e.altKey && !e.shiftKey)) return;
    const index = e.code === 'Comma' ? 3 : pages.findIndex((p) => p.key === e.key);
    if (index >= 0) {
      e.preventDefault();
      go(index);
    }
    if (e.code === 'KeyB') {
      e.preventDefault();
      collapse();
    }
    if (e.code === 'KeyF') {
      e.preventDefault();
      if (page !== 1 && page !== 2) go(1);
      await tick();
      searchBox?.focus();
      searchBox?.select();
    }
  }
  async function show(next: Mode, item: Entry | null = null, index = -1) {
    mode = next;
    compare = false;
    termIndex = index;
    target = item;
    validation = '';
    scope = prefs.terms[index]?.language ?? '';
    spoken = prefs.terms[index]?.spoken ?? '';
    written = prefs.terms[index]?.written ?? '';
    draft = item?.text ?? '';
    await tick();
    dialog.showModal();
    dialog.querySelector<HTMLElement>('input,textarea,.secondary')?.focus();
  }
  async function confirm(e: SubmitEvent) {
    e.preventDefault();
    if (submitting) return;
    submitting = true;
    validation = '';
    try {
      if (mode === 'term') {
        if (!spoken.trim() || !written.trim()) throw new Error('Заполни оба поля.');
        const terms = [...prefs.terms];
        terms[termIndex < 0 ? terms.length : termIndex] = {
          language: scope,
          spoken: spoken.trim(),
          written: written.trim(),
        };
        await update({ terms });
        search = '';
      } else if (mode === 'forget') {
        await update({ terms: prefs.terms.filter((_, idx) => idx !== termIndex) });
      } else if (mode === 'edit' && target) {
        if (!draft.trim()) throw new Error('Введи текст диктовки.');
        await invoke('edit_entry', { id: target.id, text: draft.trim() });
        await refreshHistory();
      } else if (mode === 'clear' || mode === 'delete') {
        await invoke('delete_entry', { id: target?.id ?? null });
        await refreshHistory();
      }
      dialog.close();
    } catch (error) {
      validation = error instanceof Error ? error.message : String(error);
    } finally {
      submitting = false;
    }
  }
  async function copy(text: string, id: number) {
    try {
      await invoke('copy_text', { text });
      copied = id;
      clearTimeout(copyTimer);
      copyTimer = setTimeout(() => (copied = null), 1700);
    } catch (e) {
      notify(e);
    }
  }
  function formatKey(k: string) {
    return mac
      ? ((
          { Ctrl: '⌃', Shift: '⇧', Alt: '⌥', Space: 'Пробел', Super: '⌘' } as Record<string, string>
        )[k] ?? k)
      : k;
  }
</script>

<svelte:window onkeydown={keydown} />
<svelte:head><title>{pages[page].name} · Sona</title></svelte:head>

{#snippet permissions()}
  <Access {scoped} {full} {access} refresh={refreshAccess} />
{/snippet}
{#snippet hotkey()}
  {#if wayland}
    <div class="option">
      <div>
        <strong>Сочетание клавиш</strong><small
          >В настройках системы назначь команду <code>sona --toggle</code>. Sona должна быть
          запущена.</small
        >
      </div>
    </div>
  {:else}
    <Shortcuts
      {prefs}
      {mac}
      access={full}
      {backup}
      {shortcutError}
      disabled={active || saving}
      save={update}
    />
  {/if}
{/snippet}
{#snippet langSelect()}
  <Picker
    label="Язык диктовки"
    options={langOptions}
    value={prefs.language}
    disabled={active || saving}
    choose={async (language) => {
      if (language === 'catalog') manager.open();
      else await setPref({ language });
    }}
  >
    <Globe2 size={16} />
  </Picker>
{/snippet}
{#snippet micSelect()}
  <Picker
    label="Микрофон"
    options={mics}
    value={prefs.microphone}
    disabled={active || saving}
    choose={(microphone) => setPref({ microphone })}
    refresh={microphones}
    secondary={!prefs.microphone && page === 0 && !welcome ? 'Микрофон' : ''}
  >
    <Mic size={16} />
  </Picker>
{/snippet}
{#snippet shortcut()}
  {#each shownShortcut.split('+') as key}<kbd>{formatKey(key)}</kbd>{/each}
{/snippet}
{#snippet toggle(value: boolean, label: string, description: string, fn: () => Promise<void>)}
  <button
    class="option switch"
    role="switch"
    aria-checked={value}
    aria-label={label}
    disabled={active || saving}
    onclick={fn}
  >
    <span
      ><strong>{label}</strong>{#if description}<small>{description}</small>{/if}</span
    >
    <i class="toggle"></i>
  </button>
{/snippet}
{#snippet empty(name: string, sub: string)}
  <div class="empty">
    <strong>{name}</strong>
    <p>{sub}</p>
  </div>
{/snippet}
{#snippet searchField(label: string)}
  <div class="search">
    <Search size={16} /><input
      aria-label={label}
      placeholder={label}
      bind:this={searchBox}
      bind:value={search}
      oninput={() => (limit = 40)}
    />
    {#if search}<button
        class="icon"
        aria-label="Сбросить поиск"
        onclick={() => {
          search = '';
          searchBox.focus();
        }}><X size={15} /></button
      >
    {:else}<kbd>{mac ? '⌘ F' : 'Ctrl F'}</kbd>{/if}
  </div>
{/snippet}
{#snippet copyButton(text: string, id: number)}
  <button
    class={['icon', 'copy', { copied: copied === id }]}
    aria-label="Скопировать"
    title="Скопировать"
    onclick={() => copy(text, id)}
  >
    {#if copied === id}<Check size={17} /><span class="copy-label">Скопировано</span>
    {:else}<Copy size={16} />{/if}
  </button>
{/snippet}
{#snippet row(item: Entry)}
  <article class="entry">
    <button class="read" onclick={() => show('edit', item)} title="Открыть и исправить текст">
      <time datetime={new Date(item.time * 1000).toISOString()}>{clock(item.time)}</time>
      <span class="phrase">{item.text}</span>
      <span class="length">{duration(item.duration)}</span>
      <Pencil size={14} class="pen" />
    </button>
    {@render copyButton(item.text, item.id)}
    <button
      class="icon danger"
      title="Удалить диктовку"
      aria-label="Удалить диктовку"
      onclick={() => show('delete', item)}><Trash2 size={16} /></button
    >
  </article>
{/snippet}
{#snippet historyFailure()}
  <div class="alert" role="alert">
    <CircleAlert size={18} /><span>История недоступна. {historyError}</span><button
      class="plain"
      onclick={refreshHistory}><RotateCcw size={14} />Повторить</button
    >
  </div>
{/snippet}
{#snippet navButton(i: number, p = pages[i])}
  <button
    class={['nav-button', { chosen: page === i }]}
    aria-label={p.name}
    aria-current={page === i ? 'page' : undefined}
    title={p.name + ' (' + (mac ? '⌘' : 'Ctrl+') + p.key + ')'}
    onclick={() => go(i)}
  >
    <p.icon size={18} /><span>{p.name}</span>
    {#if active && i === 0}<i class="rec-mark"></i>{/if}
  </button>
{/snippet}
<div class={['layout', { reduced }]}>
  <div class="drag" data-tauri-drag-region></div>
  <aside>
    <div class="brand-row">
      <div class="brand" data-tauri-drag-region>
        <img src={logo} width="36" height="36" alt="" /><span>Sona</span>
      </div>
      <button
        class="icon sidebar-toggle"
        aria-label={reduced ? 'Развернуть панель' : 'Свернуть панель'}
        aria-expanded={!reduced}
        title={(reduced ? 'Развернуть' : 'Свернуть') + ' панель (' + (mac ? '⌘B' : 'Ctrl+B') + ')'}
        onclick={collapse}><PanelLeft size={17} /></button
      >
    </div>
    <nav aria-label="Разделы">
      {@render navButton(0)}{@render navButton(1)}{@render navButton(2)}{@render navButton(4)}
    </nav>
    <div class="bottom">
      {@render navButton(3)}
      <div
        class="model"
        title={live.phase === 'failed' ? live.note : 'TinyASR обрабатывает речь на этом устройстве'}
      >
        <ShieldCheck size={17} /><span
          >{live.phase === 'failed'
            ? 'Ошибка модели'
            : live.phase === 'loading'
              ? 'Загрузка…'
              : 'На устройстве'}</span
        >
      </div>
    </div>
  </aside>
  <main bind:this={content}>
    <div class="body">
      <header>
        <h1>{pages[page].name}</h1>
        {#if page === 0}
          <div class="controls">
            <input
              hidden
              type="file"
              accept="audio/*,.wav,.mp3,.m4a,.flac,.ogg"
              bind:this={audioInput}
              onchange={importFile}
            />
            <button
              class="pick-trigger import-file"
              title="Расшифровать аудиофайл до 10 минут и 64 МБ"
              aria-label="Расшифровать аудиофайл"
              disabled={active || busy || saving}
              onclick={() => audioInput?.click()}
              ><FileAudio size={16} /> <span>Аудиофайл</span></button
            >
            <i></i>{@render micSelect()}<i></i>{@render langSelect()}
          </div>
        {:else if page === 2}
          <button class="primary" disabled={active || saving} onclick={() => show('term')}
            ><Plus size={16} />Добавить слово</button
          >
        {:else if page === 1 && entries.length > 0}
          <button class="plain danger" onclick={() => show('clear')}
            ><Trash2 size={15} />Очистить историю</button
          >
        {/if}
      </header>
      {#if live.phase === 'failed'}<div class="alert" role="alert">
          <CircleAlert size={18} />{live.note}
        </div>{/if}
      {#if page !== 0 && active}
        <button class="in-progress" onclick={() => go(0)}
          ><AudioLines size={17} />{decoding ? 'Подготовка аудиофайла…' : phaseLabel[live.phase]}
          <span>{decoding ? '' : duration(live.seconds)}</span><ChevronRight size={16} /></button
        >
      {/if}
      {#if (page === 0 || page === 3) && deviceError}<div class="alert" role="alert">
          {deviceError}<button class="plain" onclick={microphones}>Повторить</button>
        </div>{/if}
      {#if page === 0}
        <section class={['recorder', { active }]} aria-label="Запись">
          <div class="stage">
            {#if importing}
              <div class="file-progress" role="status">
                <FileAudio size={32} />
                <h2>{decoding ? 'Подготовка аудиофайла…' : phaseLabel[live.phase]}</h2>
                <progress
                  aria-label="Обработано"
                  max={live.total || 1}
                  value={decoding ? undefined : live.seconds}
                ></progress>
              </div>
            {:else}
              <Wave {live} {theme} />
              <div class="dial">
                <svg class="ticks" viewBox="0 0 120 120" aria-hidden="true">
                  {#each Array(72) as _, i}
                    <path
                      d={i % 6 === 0 ? 'M60 2v7' : 'M60 3v3'}
                      transform={'rotate(' + i * 5 + ' 60 60)'}
                      stroke={i % 6 === 0 ? '#98948e' : '#575451'}
                      stroke-width={i % 6 === 0 ? 1.6 : 1}
                    />
                  {/each}
                </svg>
                <button
                  class="mic"
                  aria-label={active ? 'Завершить диктовку' : 'Начать диктовку'}
                  disabled={busy}
                  title={active ? 'Завершить диктовку' : 'Начать диктовку'}
                  onclick={() => record(active ? 'stop' : 'button').catch(notify)}
                >
                  {#if busy}<LoaderCircle class="animate-spin" size={26} />
                  {:else if active}<span class="stop-shape"></span>
                  {:else}
                    <svg
                      width="32"
                      height="32"
                      viewBox="0 0 32 32"
                      fill="none"
                      stroke="currentColor"
                      stroke-width="2.25"
                      stroke-linecap="round"
                      aria-hidden="true"
                    >
                      <rect
                        x="11.25"
                        y="3"
                        width="9.5"
                        height="17"
                        rx="4.75"
                        fill="currentColor"
                        stroke="none"
                      />
                      <path d="M6.6 14v1.4a9.4 9.4 0 0 0 18.8 0V14M16 25v4M12 29h8" />
                    </svg>
                  {/if}
                </button>
              </div>
            {/if}
          </div>
          <div class="hint">
            {#if active}
              {#if !importing}<span role="status">{phaseLabel[live.phase]}</span>{/if}
              {#if !decoding}<time
                  >{duration(live.seconds)}{#if importing && live.total}
                    / {duration(live.total)}{/if}</time
                >{/if}
              {#if live.phase !== 'finishing'}<button class="plain" onclick={cancel}
                  >Отменить <kbd>Esc</kbd></button
                >{/if}
            {:else if busy}
              <span role="status">{phaseLabel[live.phase]}</span>
            {:else if shortcutError || wayland}
              <button class="plain" onclick={() => go(3)}
                >{shortcutError || 'Настроить сочетание клавиш'}<ChevronRight size={14} /></button
              >
            {:else}
              <button
                class="keys"
                title="Настроить сочетание клавиш"
                aria-label={'Изменить сочетание клавиш ' + shownShortcut}
                onclick={() => go(3)}
              >
                <span
                  >{localFn
                    ? backup
                      ? 'Для записи в фоне удерживай'
                      : 'Для записи в окне Sona удерживай'
                    : prefs.hold || prefs.shortcut === 'Fn'
                      ? 'Удерживай для записи'
                      : 'Нажми для записи'}</span
                >{@render shortcut()}
              </button>
            {/if}
          </div>
          {#if !active && !busy && !wayland && (!prefs.paste || (mac && !access))}
            <div class="paste-hint">
              <span
                >{prefs.paste
                  ? localFn
                    ? 'Настрой доступ для Fn и вставки'
                    : 'Для вставки нужен доступ к приложению'
                  : 'Включено только копирование'}</span
              >
              <button class="link" onclick={setupPaste}
                >Настроить вставку <ChevronRight size={14} /></button
              >
            </div>
          {/if}
        </section>

        {#if !live.trial && (active || (live.text && dismissed !== live.serial && (unsaved || historyError)))}
          <div class="line">
            <h2>{active ? 'Распознавание' : viewingOriginal ? 'Исходный текст' : 'Результат'}</h2>
            {#if !active}<div class="actions">
                {#if live.original}<button
                    class="plain"
                    onclick={() => (viewingOriginal = !viewingOriginal)}
                    >{viewingOriginal ? 'Вернуть результат' : 'Показать исходный'}</button
                  >{/if}
                {@render copyButton(resultText, viewingOriginal ? -2 : -1)}<button
                  class="icon"
                  aria-label="Скрыть"
                  onclick={() => (dismissed = live.serial)}><X size={16} /></button
                >
              </div>{/if}
          </div>
          <div
            bind:this={transcript}
            class="transcript"
            onscroll={({ currentTarget: e }) =>
              (follow = e.scrollHeight - e.scrollTop - e.clientHeight < 30)}
          >
            {#if !decoding && resultText}{resultText}{:else}<span
                >{importing ? 'Здесь появится текст записи.' : 'Начни говорить…'}</span
              >{/if}
          </div>
        {:else}
          <div class="line">
            <h2>
              {historyReady && !entries.length && prefs.history && !historyError
                ? 'Как начать'
                : 'Последние диктовки'}
            </h2>
            <button class="plain" onclick={() => go(1)}
              >Вся история <ChevronRight size={15} /></button
            >
          </div>
          {#if historyError}{@render historyFailure()}
          {:else if !historyReady}<p class="note" role="status">Загрузка истории…</p>
          {:else if entries.length}
            {#each entries.slice(0, 5) as item, i (item.id)}
              {#if day(item.time) !== 'Сегодня' && (!i || day(item.time) !== day(entries[i - 1].time))}
                <h3 class="day">{day(item.time)}</h3>
              {/if}
              {@render row(item)}
            {/each}
          {:else if prefs.history}
            <div class="start-guide">
              <div>
                <h3>Первая диктовка</h3>
                <p>Нажми на микрофон и произнеси фразу. Нажми ещё раз, чтобы получить текст.</p>
              </div>
              <div>
                <h3>В других приложениях</h3>
                <p>
                  {wayland
                    ? 'Назначь в системе сочетание клавиш для sona --toggle.'
                    : 'Поставь курсор в поле ввода и используй сочетание клавиш.'}
                  {prefs.paste && !wayland
                    ? 'После остановки записи Sona вставит текст, если поле доступно.'
                    : 'Текст останется в буфере обмена.'}
                </p>
              </div>
            </div>
          {:else}{@render empty(
              'История отключена',
              'Результат появится здесь до следующей диктовки.',
            )}{/if}
        {/if}
      {:else if page === 1}
        <div class="filters">
          {@render searchField('Поиск по истории')}
          <Picker
            label="Фильтр по языку"
            options={[
              { name: 'Все языки', value: '' },
              ...optionsFor([...new Set([...codes, 'mixed', ...entries.map((e) => e.language)])]),
            ]}
            value={filter}
            choose={async (v) => {
              filter = v;
              limit = 40;
            }}
          />
        </div>
        {#if !prefs.history}<p class="note">Сохранение новых диктовок отключено.</p>{/if}
        {#if historyError}{@render historyFailure()}
        {:else if !historyReady}<p class="note" role="status">Загрузка истории…</p>
        {:else if results.length}
          {#each visible as item, i (item.id)}
            {#if !i || day(item.time) !== day(visible[i - 1].time)}<h2 class="day">
                {day(item.time)}
              </h2>{/if}
            {@render row(item)}
          {/each}
          {#if results.length > limit}<button class="secondary more" onclick={() => (limit += 40)}
              >Показать ещё</button
            >{/if}
        {:else if search || filter}{@render empty(
            'Ничего не найдено',
            'Измени запрос или выбери другой язык.',
          )}
        {:else}{@render empty(
            'Пока нет диктовок',
            prefs.history
              ? 'Здесь будут храниться распознанные тексты.'
              : 'Включи сохранение в настройках.',
          )}{/if}
      {:else if page === 2}
        <p class="intro">
          Задай написание имён, названий и терминов. Например, «гит хаб» заменится на «GitHub».
        </p>
        {#if prefs.terms.length || search}
          {@render searchField('Поиск по словарю')}
          {#if terms.length}
            <div class="pair labels">
              <span>Как произносишь</span><span></span><span>Как писать</span>
            </div>
            {#each terms as t (t.index)}
              <div class="term">
                <button
                  class="pair"
                  title="Изменить слово"
                  disabled={active || saving}
                  onclick={() => show('term', null, t.index)}
                >
                  <span
                    >{t.spoken}{#if t.language}<small class="scope">{languages[t.language]}</small
                      >{/if}</span
                  ><ArrowRight size={15} /><strong>{t.written}</strong><Pencil size={15} />
                </button>
                <button
                  disabled={active || saving}
                  class="icon danger"
                  aria-label="Удалить правило"
                  onclick={() => show('forget', null, t.index)}><Trash2 size={16} /></button
                >
              </div>
            {/each}
          {:else}{@render empty(
              'Ничего не найдено',
              'Проверь произношение или написание слова.',
            )}{/if}
        {:else}
          {@render empty('Словарь пока пуст', 'Добавь слово и укажи, как его нужно записывать.')}
        {/if}
      {:else if page === 4}
        {#if historyError}{@render historyFailure()}
        {:else if historyReady}<Stats {entries} enabled={prefs.history} />
        {:else}<p class="note">Загрузка истории…</p>{/if}
      {:else}
        <h2 class="subtitle">Оформление</h2>
        <Palettes {theme} glow={prefs.glow} disabled={saving || active} save={update} />
        <h2 class="subtitle">Запись</h2>
        <div class="option"><strong>Микрофон</strong>{@render micSelect()}</div>
        <div class="option">
          <div>
            <strong>Язык речи</strong>{#if prefs.language === 'auto'}<small
                >Один язык на всю запись. Список можно изменить в языковых пакетах.</small
              >{:else if prefs.language === 'mixed'}<small
                >Сделай паузу чуть дольше секунды. Выбраны {prefs.mixedLanguages
                  .map((c) => languages[c])
                  .join(', ')}.</small
              >{/if}
          </div>
          {@render langSelect()}
        </div>
        <div class="option">
          <div>
            <strong>Языковые пакеты</strong><small
              >Избранное, автоопределение и смена языка после паузы</small
            >
          </div>
          <button class="secondary" disabled={active || saving} onclick={() => manager.open(0)}
            >Управлять <ChevronRight size={14} /></button
          >
        </div>
        {@render hotkey()}
        {#if !wayland && prefs.shortcut !== 'Fn'}
          {@render toggle(
            prefs.hold,
            'Удерживать для записи',
            prefs.hold
              ? 'Отпусти клавиши, чтобы завершить диктовку.'
              : 'Нажми сочетание ещё раз, чтобы остановить запись.',
            () => setPref({ hold: !prefs.hold }),
          )}
        {/if}
        <div class="option">
          <div>
            <strong>Автоостановка</strong><small
              >После паузы в речи. При удержании клавиш запись идёт до отпускания.</small
            >
          </div>
          <Picker
            label="Автоостановка"
            value={String(prefs.autoStop ?? 0)}
            disabled={active || saving}
            options={[
              { name: 'Выкл.', value: '0' },
              { name: 'После 2 с', value: '2' },
              { name: 'После 3 с', value: '3' },
              { name: 'После 5 с', value: '5' },
            ]}
            choose={(value) => setPref({ autoStop: Number(value) })}
          />
        </div>
        <h2 class="subtitle">Качество диктовки</h2>
        {@render toggle(
          prefs.cleanText,
          'Убирать запинки',
          'Убирает «эм», повторы начала фразы и явные поправки времени. Исходный текст можно посмотреть в записи.',
          () => setPref({ cleanText: !prefs.cleanText }),
        )}
        {@render toggle(
          prefs.voiceLayout,
          'Абзацы голосом',
          'Произнеси «новый абзац» или «новая строка» между фразами с короткими паузами.',
          () => setPref({ voiceLayout: !prefs.voiceLayout }),
        )}
        <h2 class="subtitle">Индикация записи</h2>
        {@render toggle(
          prefs.glow,
          'Сияние панели',
          'Яркость контура меняется вместе с голосом при диктовке в других приложениях.',
          () => setPref({ glow: !prefs.glow }),
        )}
        {@render toggle(
          prefs.sounds,
          'Звуки записи',
          'Короткие сигналы при включении и выключении микрофона.',
          () => setPref({ sounds: !prefs.sounds }),
        )}
        <button class="link access" disabled={active || saving} onclick={() => (welcome = true)}
          >Пройти настройку и проверить микрофон <ChevronRight size={14} /></button
        >
        <h2 class="subtitle">Текст и приложение</h2>
        {#if wayland}<p class="note">В Wayland текст копируется в буфер для ручной вставки.</p>
        {:else}
          <div id="paste-settings">
            {@render toggle(
              prefs.paste,
              'Автоматическая вставка',
              prefs.paste
                ? mac && !access
                  ? 'Выбери, куда Sona сможет вставлять текст после диктовки.'
                  : 'Начни диктовку горячими клавишами. Если вставить текст в активное поле не получится, Sona скопирует его в буфер.'
                : 'В других приложениях вставляй текст из буфера вручную.',
              () => setPref({ paste: !prefs.paste }),
            )}
            {#if mac && (prefs.paste || prefs.shortcut === 'Fn')}
              {@render permissions()}
            {/if}
          </div>
        {/if}
        {@render toggle(
          prefs.history,
          'Сохранять историю',
          'Только текст на этом устройстве. Удалить записи можно в истории.',
          () => setPref({ history: !prefs.history }),
        )}
        {@render toggle(autostart, 'Запускать при входе в систему', '', startup)}
        <footer>
          <span>TinyASR распознаёт речь на устройстве. Аудио не сохраняется.</span><span
            >Sona 1.0.0</span
          >
        </footer>
      {/if}
    </div>
  </main>
</div>

{#if welcome}
  <Welcome
    {prefs}
    {live}
    {active}
    {saving}
    mic={micSelect}
    language={langSelect}
    {hotkey}
    {permissions}
    needsAccess={mac && ((prefs.paste && !access) || localFn)}
    finish={finishWelcome}
  />
{/if}
<Languages
  bind:this={manager}
  bind:prefs
  bind:installed
  disabled={active || saving}
  save={update}
/>
<dialog
  bind:this={dialog}
  aria-labelledby="modal-title"
  onclose={() => {
    target = null;
    draft = '';
  }}
>
  <form onsubmit={confirm}>
    <div class="line">
      <h2 id="modal-title">{compare ? 'Исходный текст' : title}</h2>
      <button class="icon" type="button" aria-label="Закрыть" onclick={() => dialog.close()}
        ><X size={17} /></button
      >
    </div>
    {#if mode === 'term'}
      <label
        >Язык правила
        <select class="term-language" bind:value={scope}>
          <option value="">Все языки</option>
          {#each [...new Set([...codes, ...(scope ? [scope] : [])])] as code}<option value={code}
              >{languages[code]}</option
            >{/each}
        </select>
      </label>
      <label
        >Как произносишь<input
          required
          maxlength="80"
          placeholder="гит хаб"
          bind:value={spoken}
        /></label
      >
      <label
        >Как писать<input
          required
          maxlength="80"
          placeholder="GitHub"
          bind:value={written}
        /></label
      >
    {:else if mode === 'edit' && target}
      <div class="metadata">
        <span>{day(target.time)} в {clock(target.time)}</span><span
          >{duration(target.duration)}</span
        ><span>{languages[target.language]}</span>
        {#if target.original && !compare}
          <button type="button" class="link compare" onclick={() => (compare = true)}
            >Показать исходный</button
          >
        {:else if target.original}
          <div class="compare">{@render copyButton(target.original, -3)}</div>
        {/if}
      </div>
      {#if compare && target.original}
        <textarea readonly aria-label="Исходный текст" value={target.original}></textarea>
      {:else}
        <textarea
          aria-label="Текст диктовки"
          bind:value={draft}
          required
          onkeydown={(e) => {
            if ((e.metaKey || e.ctrlKey) && e.key === 'Enter')
              e.currentTarget.form?.requestSubmit();
          }}
        ></textarea>
      {/if}
    {:else if mode === 'forget'}<p>
        «{prefs.terms[termIndex]?.spoken}» больше не будет заменяться на «{prefs.terms[termIndex]
          ?.written}».
      </p>
    {:else}<p>
        {mode === 'clear'
          ? 'Все сохранённые тексты будут удалены с этого устройства.'
          : 'Текст исчезнет из истории.'} Это действие нельзя отменить.
      </p>{/if}
    {#if validation}<p class="error" role="alert">{validation}</p>{/if}
    <div class="dialog-actions">
      {#if compare && target?.original}
        <button type="button" class="secondary" onclick={() => (compare = false)}>Назад</button>
        <button
          type="button"
          class="primary"
          onclick={() => {
            draft = target?.original ?? draft;
            compare = false;
          }}>Использовать исходный</button
        >
      {:else}
        <button class="secondary" type="button" onclick={() => dialog.close()}>Отмена</button>
        <button class={['primary', { delete: destructive }]} disabled={submitting} type="submit"
          >{destructive ? 'Удалить' : 'Сохранить'}{#if mode === 'edit'}<CornerDownLeft
              size={14}
            />{/if}</button
        >
      {/if}
    </div>
  </form>
</dialog>
{#if toast}<div class="toast" role="status">{toast}</div>{/if}
<span class="sr-only" role="status">{copied !== null ? 'Текст скопирован' : ''}</span>
