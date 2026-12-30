<script lang="ts">
  import { tr, ui } from './locale.svelte';

  import { Channel, invoke } from '@tauri-apps/api/core';
  import { Check, Star, Download, Trash2, Search, X, Globe2 } from '@lucide/svelte';
  import {
    packs,
    base,
    title,
    details,
    family,
    defaults,
    matches,
    languages,
    installedCodes,
    type Installed,
  } from './languages';
  import { snapshot, type Prefs } from './data';
  let {
    installed = $bindable(),
    prefs = $bindable(),
    disabled,
    save,
  }: {
    installed: Installed;
    prefs: Prefs;
    disabled: boolean;
    save: (p: Partial<Prefs>) => Promise<void>;
  } = $props();
  let dialog: HTMLDialogElement;
  let input: HTMLInputElement;
  let added = $state<string[]>([]);
  let tab = $state(0),
    search = $state(''),
    error = $state(''),
    message = $state(''),
    confirm = $state(''),
    busy = $state(''),
    percent = $state(0),
    canceling = $state(false),
    removing = $state(false);
  const codes = $derived(installedCodes(installed));
  const auto = $derived(prefs.autoLanguages.length ? prefs.autoLanguages : defaults(codes));
  const q = $derived(search.trim().toLowerCase());
  const shown = $derived(
    [...new Set([...added.filter((c) => codes.includes(c)), ...codes])].filter((c) =>
      matches(c, q),
    ),
  );
  const size = (n: number) =>
    (n / 1e6).toLocaleString(ui.language, { maximumFractionDigits: 1 }) + tr(' МБ');
  const total = $derived(Object.values(installed).reduce((a, b) => a + b, 0));
  const list = $derived(
    packs
      .map((p) => ({ ...p, name: title(p.id, p.codes) }))
      .sort((a, b) => a.name.localeCompare(b.name, ui.language)),
  );
  const filtered = $derived(
    list.filter(
      (p) =>
        p.id.toLowerCase().includes(q) ||
        p.name.toLowerCase().includes(q) ||
        p.codes.some((c) => matches(c, q) && (c !== 'en' || p.id === base)),
    ),
  );
  const groups = $derived([
    filtered.filter((p) => p.id === base || installed[p.id]),
    filtered.filter((p) => p.id !== base && !installed[p.id]),
  ]);

  function show(i: number) {
    tab = i;
    search = '';
    confirm = '';
    error = '';
    message = '';
  }
  export function open(i = 1) {
    added = [];
    show(i);
    dialog.showModal();
    input.focus();
  }
  async function change(diff: Partial<Prefs>) {
    error = '';
    message = '';
    try {
      await save(diff);
    } catch (e) {
      error = tr(String(e));
    }
  }
  function toggle(key: 'favorites' | 'autoLanguages' | 'mixedLanguages', code: string) {
    const current = key === 'autoLanguages' ? auto : prefs[key];
    let next = current.filter((c) => c !== code);
    if (!current.includes(code)) {
      if (key !== 'favorites') next = next.filter((c) => family(c) !== family(code));
      next.push(code);
    }
    if (key === 'mixedLanguages' && next.length < 2) {
      error = tr('Для смены после паузы нужны два языка. Сначала добавь ещё один.');
      return;
    }
    if (key === 'autoLanguages' && !next.length) {
      error = tr('Оставь хотя бы один язык для автоопределения.');
      return;
    }
    void change({ [key]: next });
  }
  async function download(id: string) {
    if (busy) return;
    busy = id;
    added = [];
    percent = 0;
    error = '';
    message = '';
    confirm = '';
    canceling = false;
    const progress = new Channel<number>();
    progress.onmessage = (n) => {
      if (busy === id) percent = n;
    };
    try {
      const before = codes;
      installed = await invoke<Installed>('install_pack', { id, progress });
      added = installedCodes(installed).filter((c) => !before.includes(c));
      show(0);
      message = tr('Пакет установлен. Нажми на язык, чтобы диктовать на нём.');
    } catch (e) {
      if (!canceling) error = tr(String(e));
      else message = tr('Загрузка отменена.');
    } finally {
      busy = '';
      canceling = false;
    }
  }
  async function cancel() {
    canceling = true;
    try {
      await invoke('cancel_pack');
    } catch (e) {
      error = tr(String(e));
      canceling = false;
    }
  }
  async function remove(id: string) {
    removing = true;
    error = '';
    message = '';
    try {
      await invoke('remove_pack', { id });
      const s = await snapshot();
      installed = s.installed;
      prefs = s.prefs;
      confirm = '';
      message = tr('Пакет удалён. История и словарь сохранены.');
    } catch (e) {
      error = tr(String(e));
    } finally {
      removing = false;
    }
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="languages-heading"
  class="languages"
  oncancel={(e) => {
    if (removing) e.preventDefault();
  }}
>
  <div class="line">
    <h2 id="languages-heading">{tr('Языки диктовки')}</h2>
    <button
      class="icon"
      aria-label={tr('Закрыть')}
      disabled={removing}
      onclick={() => dialog.close()}><X size={17} /></button
    >
  </div>
  <div class="tools">
    <div class="tabs">
      <button aria-pressed={tab === 0} onclick={() => show(0)}
        >{tr('Мои языки ·')} {codes.length}</button
      >
      <button aria-pressed={tab === 1} onclick={() => show(1)}>{tr('Каталог')}</button>
    </div>
    <div class="find">
      <Search size={15} /><input
        bind:this={input}
        aria-label={tr('Поиск языка')}
        placeholder={tr('Поиск языка')}
        type="search"
        bind:value={search}
      />
    </div>
  </div>
  {#if busy}
    <div class="loading" role="status">
      <span
        >{canceling
          ? tr('Отмена…')
          : percent >= 98
            ? tr('Проверка…')
            : tr('Загрузка · ') + percent + '%'}</span
      >
      <progress max="100" value={percent}></progress><button
        class="link"
        disabled={canceling}
        onclick={cancel}>{tr('Отменить')}</button
      >
    </div>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{:else if message}<p
      class="message"
      role="status"
    >
      {message}
    </p>{/if}
  {#if tab === 0}
    <p class="hint">
      {tr(
        'Звезда поднимает язык в меню. «Авто» выбирает язык один раз, «После паузы» определяет его заново между фразами.',
      )}
    </p>
    <div class="columns head">
      <span>{tr('Язык')}</span><span>{tr('Авто')}</span><span>{tr('После паузы')}</span>
    </div>
    <div class="scroll">
      {#each shown as code (code)}
        <div class="columns row">
          <div class="name">
            <button
              class="icon favorite"
              title={tr('Избранное')}
              aria-label={tr('Избранное · ') + languages[code]}
              aria-pressed={prefs.favorites.includes(code)}
              disabled={disabled || removing}
              onclick={() => toggle('favorites', code)}
              ><Star
                size={15}
                fill={prefs.favorites.includes(code) ? 'currentColor' : 'none'}
              /></button
            >
            <button
              class="choose"
              aria-pressed={prefs.language === code}
              disabled={disabled || removing}
              onclick={() => change({ language: code })}
              >{languages[code]}{#if prefs.language === code}<Check size={16} />{/if}</button
            >
          </div>
          {#each ['autoLanguages', 'mixedLanguages'] as key}
            <button
              role="checkbox"
              class="box"
              aria-label={(key === 'autoLanguages' ? tr('Авто') : tr('После паузы')) +
                ' · ' +
                languages[code]}
              aria-checked={(key === 'autoLanguages' ? auto : prefs.mixedLanguages).includes(code)}
              disabled={disabled || removing}
              onclick={() =>
                toggle(key === 'autoLanguages' ? 'autoLanguages' : 'mixedLanguages', code)}
            >
              <span><Check size={13} /></span></button
            >
          {/each}
        </div>
      {:else}<p class="none">
          {tr('Язык не установлен.')}
          <button
            class="link"
            onclick={() => {
              tab = 1;
            }}>{tr('Найти в каталоге')}</button
          >
        </p>{/each}
    </div>
    <div class="footer">
      <button
        class="link"
        disabled={disabled || !prefs.autoLanguages.length}
        onclick={() => change({ autoLanguages: [] })}>{tr('Все языки в «Авто»')}</button
      >
      <button class="secondary" {disabled} onclick={() => change({ language: 'auto' })}
        >{#if prefs.language === 'auto'}<Check size={15} />{/if}{tr('Авто')}</button
      >
      <button class="secondary" {disabled} onclick={() => change({ language: 'mixed' })}
        >{#if prefs.language === 'mixed'}<Check size={15} />{/if}{tr('После паузы')}</button
      >
    </div>
  {:else}
    <div class="scroll">
      {#each groups as group, i}
        {#if group.length}
          <h3>{i ? tr('Доступны для загрузки') : tr('На устройстве')} · {group.length}</h3>
          {#each group as pack (pack.id)}
            <div class="pack row">
              <div class="desc">
                <strong>{pack.name}</strong>
                {#if details(pack.id, pack.codes)}<small title={details(pack.id, pack.codes)}
                    >{details(pack.id, pack.codes)}</small
                  >{/if}
              </div>
              {#if pack.id === base}<small>{tr('Встроен')}</small><span class="base"
                  ><Check size={16} /></span
                >
              {:else}
                <small>{size(installed[pack.id] || pack.size)}</small>
                {#if installed[pack.id]}
                  <button
                    class="icon danger"
                    disabled={disabled || !!busy || removing}
                    aria-label={tr('Удалить · ') + pack.name}
                    title={tr('Удалить пакет')}
                    onclick={() => {
                      confirm = pack.id;
                      error = '';
                      message = '';
                    }}><Trash2 size={16} /></button
                  >
                {:else}
                  <button
                    class="icon install"
                    disabled={!!busy || removing}
                    aria-label={tr('Скачать · ') + pack.name}
                    title={tr('Скачать пакет')}
                    onclick={() => download(pack.id)}><Download size={17} /></button
                  >
                {/if}{/if}
            </div>
            {#if confirm === pack.id}
              <div class="confirm">
                <p>
                  {tr(
                    'Удалить весь пакет? Если выбранный язык станет недоступен, Sona переключится на русский.',
                  )}
                </p>
                <button class="secondary" disabled={removing} onclick={() => (confirm = '')}
                  >{tr('Отмена')}</button
                >
                <button
                  class="primary delete"
                  disabled={disabled || removing}
                  onclick={() => remove(pack.id)}>{tr('Удалить пакет')}</button
                >
              </div>
            {/if}
          {/each}
        {/if}
      {/each}
      {#if !filtered.length}<p class="none">
          {tr('Язык не найден. Попробуй другое название.')}
        </p>{/if}
    </div>
    <div class="footer">
      <Globe2 size={15} /><small>{tr('Пакеты с Hugging Face · Диктовка офлайн')}</small><small
        class="space">{tr('Загружено')} {size(total)}</small
      >
    </div>
  {/if}
</dialog>

<style>
  dialog.languages {
    width: min(590px, 94vw);
    height: min(610px, 90vh);
    padding: 19px 24px 0;
  }
  dialog[open] {
    display: flex;
    flex-direction: column;
  }
  .tools,
  .tabs,
  .find,
  .loading,
  .name,
  .footer,
  .pack,
  .confirm,
  .choose {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .tools {
    justify-content: space-between;
    margin-bottom: 12px;
  }
  .tabs {
    padding: 3px;
    border-radius: 10px;
    background: var(--canvas);
    gap: 2px;
  }
  .tabs button {
    border-radius: 8px;
    padding: 6px 12px;
    color: var(--muted);
    font-size: 13px;
    font-weight: 510;
  }
  .tabs [aria-pressed='true'] {
    background: var(--hover);
    color: var(--text);
  }
  .find {
    position: relative;
    color: var(--muted);
  }
  .find :global(svg) {
    position: absolute;
    left: 10px;
  }
  .find input {
    margin: 0;
    width: 196px;
    height: 35px;
    padding-left: 32px;
    font-size: 13px;
    color: var(--text);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    overscroll-behavior: contain;
  }
  h3,
  .head {
    color: var(--muted);
    font-size: 12px;
    padding: 12px 0 7px;
    border-bottom: 1px solid var(--edge);
  }
  .row {
    min-height: 48px;
    border-bottom: 1px solid var(--line);
    padding: 7px 0;
  }
  .desc {
    flex: 1;
    min-width: 0;
  }
  .desc small {
    display: block;
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .desc strong {
    font-weight: 510;
  }
  .base {
    width: 32px;
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .install,
  .favorite[aria-pressed='true'],
  .choose[aria-pressed='true'],
  .choose:hover,
  .message {
    color: var(--accent);
  }
  .install {
    background: var(--hover);
    border-radius: 50%;
  }
  .install:hover {
    background: var(--accent);
    color: var(--on-accent);
  }
  .columns {
    display: grid;
    grid-template-columns: 1fr 80px 105px;
    align-items: center;
  }
  .head span:not(:first-child) {
    text-align: center;
  }
  .box {
    height: 32px;
    display: grid;
    place-items: center;
  }
  .box span {
    border: 1px solid var(--muted);
    border-radius: 5px;
    width: 17px;
    height: 17px;
    display: grid;
    place-items: center;
    color: transparent;
  }
  .box[aria-checked='true'] span {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
  .choose {
    padding: 4px;
    text-align: left;
  }
  .footer {
    border-top: 1px solid var(--edge);
    padding: 14px 0;
    min-height: 61px;
  }
  .footer .link {
    margin-right: auto;
  }
  .space {
    margin-left: auto;
  }
  .footer small,
  .hint,
  .message,
  .loading {
    font-size: 12.5px;
  }
  .loading {
    margin: 6px 0;
  }
  progress {
    flex: 1;
    height: 6px;
    appearance: none;
    border-radius: 4px;
    overflow: hidden;
    background: var(--edge);
    accent-color: var(--accent);
  }
  progress::-webkit-progress-bar {
    background: var(--edge);
  }
  progress::-webkit-progress-value {
    background: var(--accent);
  }
  .none {
    text-align: center;
    margin: 32px 0;
  }
  .confirm {
    padding: 12px 0;
  }
  .confirm p {
    font-size: 13px;
  }
  button:focus-visible {
    outline-offset: -2px;
  }
</style>
