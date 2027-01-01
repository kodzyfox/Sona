<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { Check, Download, Search } from '@lucide/svelte';
  import { tr, ui } from './locale.svelte';
  import {
    codes,
    installedCodes,
    installPack,
    languages,
    matches,
    packs,
    type Installed,
  } from './languages';
  import type { Prefs } from './data';

  let {
    installed = $bindable(),
    busy = $bindable(),
    prefs,
    disabled,
    save,
  }: {
    installed: Installed;
    busy: boolean;
    prefs: Prefs;
    disabled: boolean;
    save: (change: Partial<Prefs>) => Promise<void>;
  } = $props();
  let query = $state(''),
    downloading = $state(''),
    percent = $state(0),
    canceling = $state(false),
    error = $state(''),
    notice = $state('');
  const available = $derived(installedCodes(installed));
  const options = $derived.by(() => {
    const ordered = [...codes].sort((a, b) =>
      languages[a].localeCompare(languages[b], ui.language),
    );
    return [
      ...new Set([
        prefs.language,
        ...ordered.filter((code) => available.includes(code)),
        ...ordered,
      ]),
    ];
  });
  const filtered = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return options
      .filter((code) => !q || matches(code, q) || languages[code]?.toLowerCase().includes(q))
      .map((code) => ({
        code,
        selected: code === prefs.language,
        pack: available.includes(code) ? undefined : packFor(code),
      }));
  });
  const packFor = (code: string) => packs.find((p) => p.codes.includes(code));
  async function select(code: string) {
    if (busy || disabled || code === prefs.language) return;
    error = notice = '';
    busy = true;
    try {
      if (!available.includes(code)) {
        const pack = packFor(code);
        if (!pack) throw tr('Язык не установлен.');
        downloading = code;
        percent = 0;
        installed = await installPack(pack.id, (n) => {
          if (downloading === code) percent = n;
        });
        if (!installedCodes(installed).includes(code)) throw tr('Язык не установлен.');
        if (canceling) return;
      }
      await save({ language: code });
      query = '';
    } catch (e) {
      if (canceling) notice = tr('Загрузка отменена.');
      else error = tr(String(e));
    } finally {
      busy = false;
      canceling = false;
      downloading = '';
    }
  }
  async function cancel() {
    canceling = true;
    try {
      await invoke('cancel_pack');
    } catch (e) {
      canceling = false;
      error = tr(String(e));
    }
  }
</script>

<div class="find">
  <Search size={16} /><input
    type="search"
    aria-label={tr('Поиск языка')}
    placeholder={tr('Поиск языка')}
    bind:value={query}
    disabled={busy}
  />
</div>
{#if downloading}
  <div class="downloading" role="status">
    <strong>{languages[downloading]}</strong>
    <span>{canceling ? tr('Отмена…') : percent >= 98 ? tr('Проверка…') : percent + '%'}</span>
    <button class="link" disabled={canceling || percent >= 100} onclick={cancel}
      >{tr('Отменить')}</button
    >
    <progress max="100" value={percent}></progress>
  </div>
{:else}
  {#key query + prefs.language}
    <div class="choices">
      {#each filtered as { code, selected, pack } (code)}
        <button
          class={{ selected }}
          aria-pressed={selected}
          disabled={disabled || busy}
          onclick={() => select(code)}
        >
          <span>{languages[code]}</span>
          {#if selected}<Check size={17} />
          {:else if pack}
            <small title={pack.codes.map((c) => languages[c]).join(', ')}
              ><Download size={14} />{tr('Скачать')} · {(pack.size / 1e6).toFixed(1)}{tr(
                ' МБ',
              )}</small
            >
          {:else}<small>{tr('На устройстве')}</small>{/if}
        </button>
      {:else}
        <p>{tr('Язык не найден. Попробуй другое название.')}</p>
      {/each}
    </div>
  {/key}
{/if}
{#if error}<p class="error" role="alert">{error}</p>{:else if notice}<p role="status">
    {notice}
  </p>{/if}

<style>
  .find,
  .choices button,
  small {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .find {
    padding-left: 12px;
    background: var(--canvas);
    border-radius: 10px;
    color: var(--muted);
    border: 1px solid var(--edge);
  }
  .find:focus-within {
    border-color: var(--accent);
  }
  .find input {
    margin: 0;
    padding: 9px 10px 9px 0;
    width: 100%;
    border: none;
    outline: none;
    box-shadow: none;
    background: transparent;
    color: var(--text);
  }
  .choices {
    height: min(212px, 36vh);
    overflow-y: auto;
    margin: 10px -2px 0;
    padding: 2px;
    scrollbar-width: thin;
  }
  .choices button {
    width: 100%;
    min-height: 41px;
    border-radius: 9px;
    justify-content: space-between;
    padding: 8px 12px;
    text-align: left;
  }
  .choices button:hover {
    background: var(--hover);
  }
  .choices button.selected {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    color: var(--accent);
  }
  small {
    font-size: 12px;
    color: var(--muted);
    flex-shrink: 0;
  }
  .downloading {
    display: grid;
    grid-template-columns: 1fr auto auto;
    gap: 14px;
    align-items: center;
    padding: 32px 0;
  }
  progress {
    width: 100%;
    grid-column: 1/-1;
    accent-color: var(--accent);
  }
  p {
    margin: 10px 0;
    overflow-wrap: anywhere;
  }
</style>
