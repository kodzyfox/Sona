<script lang="ts">
  import { tr } from './locale.svelte';

  import { onDestroy } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { Keyboard, X } from '@lucide/svelte';
  import { shortcuts, shortcutName, type Prefs } from './data';
  import Picker from './Picker.svelte';

  let {
    prefs,
    mac,
    disabled,
    access,
    backup,
    save,
    shortcutError,
  }: {
    prefs: Prefs;
    mac: boolean;
    disabled: boolean;
    access: boolean;
    backup: boolean;
    save: (p: Partial<Prefs>) => Promise<void>;
    shortcutError: string;
  } = $props();
  let editor: HTMLDialogElement;
  const titleId = $props.id();
  let capturing = $state(false),
    draft = $state(''),
    error = $state(''),
    failed = $state('');
  const options = $derived([
    ...[...new Set([...shortcuts, ...(mac ? ['Fn'] : []), prefs.shortcut])].map((value) => ({
      value,
      name: shortcutName(value, mac),
    })),
    { value: 'custom', name: tr('Своё сочетание…') },
  ]);
  function end() {
    if (capturing) void invoke('shortcut_capture', { editing: false });
    capturing = false;
    draft = '';
    error = '';
  }
  onDestroy(end);
  async function select(value: string) {
    failed = '';
    try {
      if (value === 'custom') {
        await invoke('shortcut_capture', { editing: true });
        capturing = true;
        editor.showModal();
        editor.querySelector<HTMLElement>('.capture')?.focus();
      } else await save({ shortcut: value });
    } catch (e) {
      end();
      failed = tr(String(e));
    }
  }
  function capture(e: KeyboardEvent) {
    if (!capturing || ['Escape', 'Tab', 'Shift', 'Meta', 'Control', 'Alt'].includes(e.key)) return;
    if (e.key === 'Enter' && !e.ctrlKey && !e.altKey && !e.metaKey) {
      if (e.target instanceof HTMLButtonElement) return;
      e.preventDefault();
      if (draft) void apply();
      return;
    }
    if (
      e.code === 'Space' &&
      e.target instanceof HTMLButtonElement &&
      !e.ctrlKey &&
      !e.altKey &&
      !e.metaKey
    )
      return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat || disabled) return;
    error = '';
    const key = e.code.replace(/^Key|^Digit/, '');
    const fn = /^F([1-9]|1[0-9])$/.test(key);
    if (
      !fn &&
      (!/^(?:[A-Z0-9]|Space|Enter|ArrowUp|ArrowDown|ArrowLeft|ArrowRight|Backquote|Minus|Equal)$/.test(
        key,
      ) ||
        !(e.ctrlKey || e.altKey || e.metaKey))
    ) {
      draft = '';
      error = tr('Нажми клавишу с Ctrl, Alt или системной клавишей либо выбери F1–F19.');
      return;
    }
    draft = [
      e.ctrlKey && 'Ctrl',
      e.altKey && 'Alt',
      e.shiftKey && 'Shift',
      e.metaKey && 'Super',
      key,
    ]
      .filter(Boolean)
      .join('+');
  }
  async function apply() {
    if (disabled || !draft) return;
    try {
      await save({ shortcut: draft });
      editor.close();
    } catch (e) {
      error = tr(String(e));
    }
  }
</script>

<svelte:window onkeydown={capture} />
<div class="option">
  <div>
    <strong>{tr('Сочетание клавиш')}</strong>
    {#if prefs.shortcut === 'Fn'}<small>
        {tr('Удерживай Fn для записи. Короткое нажатие пропускается.')}
        {#if !access}{backup
            ? tr(
                'Если Fn недоступна в других приложениях, резервное сочетание — Ctrl + Shift + Пробел.',
              )
            : tr('Для Fn в фоне проверь доступ ниже или выбери другое сочетание.')}{/if}</small
      >{/if}
    {#if shortcutError || failed}<small role="alert" class="error"
        >{failed || tr(shortcutError)}</small
      >{/if}
  </div>
  <Picker
    label={tr('Сочетание клавиш')}
    value={prefs.shortcut}
    {disabled}
    {options}
    choose={select}
  />
</div>
<dialog bind:this={editor} aria-labelledby={titleId} onclose={end}>
  <div class="line">
    <h2 id={titleId}>{tr('Своё сочетание')}</h2>
    <button class="icon" aria-label={tr('Закрыть')} onclick={() => editor.close()}
      ><X size={17} /></button
    >
  </div>
  <p>{tr('Нажми сочетание на клавиатуре. Чтобы отменить, нажми Esc.')}</p>
  <div class="capture" tabindex="-1" aria-live="polite">
    {#if draft}{#each draft.split('+') as key}<kbd>{shortcutName(key, mac)}</kbd>{/each}
    {:else}<Keyboard size={22} />{tr('Жду нажатия…')}{/if}
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="dialog-actions">
    <button class="secondary" onclick={() => editor.close()}>{tr('Отмена')}</button>
    <button class="primary" disabled={!draft || disabled} onclick={apply}>{tr('Сохранить')}</button>
  </div>
</dialog>

<style>
  .capture {
    display: flex;
    gap: 7px;
    align-items: center;
    justify-content: center;
    height: 90px;
    background: var(--canvas);
    border-radius: 11px;
    border: 1px solid var(--edge);
    margin-top: 20px;
    color: var(--muted);
  }
  .capture kbd {
    font-size: 15px;
    line-height: 30px;
    padding: 0 10px;
  }
</style>
