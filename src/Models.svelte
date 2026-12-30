<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { Check, Trash2, X, Timer, Download } from '@lucide/svelte';
  import { record, type Live, type Prefs } from './data';
  import { tr } from './locale.svelte';
  let {
    live,
    prefs,
    models,
    engines = $bindable(),
    installing = $bindable(),
    notify,
    save,
    blocked,
  }: {
    live: Live;
    prefs: Prefs;
    models: { value: string; name: string; mb: number }[];
    engines: string[];
    installing: boolean;
    notify: (e: unknown) => void;
    save: (v: Partial<Prefs>) => Promise<void>;
    blocked: boolean;
  } = $props();
  let dialog: HTMLDialogElement;
  let sizes = $state<Record<string, number>>({}),
    pending = $state(''),
    error = $state(''),
    removing = $state(''),
    stopping = $state(false);
  let suggested = $derived(
    sizes.ram >= 7500 && !prefs.eco && ['auto', 'ru', 'en', 'uk'].includes(prefs.language)
      ? 'whisper-small'
      : 'tinyasr',
  );
  const mb = (id: string) => Math.round((sizes[id] || 0) / 1e6);
  async function measure() {
    try {
      sizes = await invoke<Record<string, number>>('engine_sizes');
    } catch (e) {
      error = String(e);
    }
  }
  export function open() {
    removing = '';
    dialog.showModal();
    void measure();
  }
  async function install(id: string) {
    pending = id;
    installing = true;
    error = '';
    stopping = false;
    removing = '';
    const timer = setInterval(measure, 800);
    try {
      await invoke('install_engine', { id });
      engines = [...engines, id];
      if (!blocked) await save({ engine: id });
      if (!dialog.open) notify(tr('Модель установлена'));
    } catch (e) {
      error = String(e);
    } finally {
      clearInterval(timer);
      if (!dialog.open && error) notify(error);
      pending = '';
      installing = false;
      await measure();
    }
  }
  async function remove(id: string) {
    if (removing !== id) {
      removing = id;
      return;
    }
    try {
      await invoke('remove_engine', { id });
      engines = engines.filter((x) => x !== id);
      await measure();
      error = '';
    } catch (e) {
      error = String(e);
    } finally {
      removing = '';
    }
  }
  function report(e: unknown) {
    error = String(e);
    stopping = false;
  }
</script>

<dialog
  bind:this={dialog}
  aria-label={tr('Модели')}
  oncancel={(e) => {
    if (live.trial && blocked) e.preventDefault();
  }}
>
  <div class="line">
    <h2>{tr('Модели')}</h2>
    <button
      class="icon"
      aria-label={tr('Закрыть')}
      disabled={live.trial && blocked}
      onclick={() => dialog.close()}><X size={17} /></button
    >
  </div>
  <p>
    {tr(
      'Во время записи работает TinyASR. Выбранная модель уточняет результат после остановки для русского, английского и украинского. В режиме «После паузы» работает только TinyASR.',
    )}
  </p>
  {#each models.map( (m) => ({ ...m, id: m.value, ready: !m.mb || engines.includes(m.value), chosen: prefs.engine === m.value, progress: Math.min(99, Math.floor((mb(m.value) * 100) / (m.mb || 1))) }) ) as { id, ready, chosen, progress, ...m }}
    <div class="option">
      <div>
        <strong>{m.name}</strong>
        <small
          >{!m.mb
            ? tr('Встроена')
            : ready
              ? mb(id) + ' MB'
              : (mb(id) ? mb(id) + ' / ' : '') + '~' + m.mb + ' MB'}
          {#if id === suggested}
            · <span title={tr('Оценка по объёму памяти, языку и режиму экономии')}
              >{tr('Рекомендуем')}</span
            >{/if}</small
        >
        {#if pending === id}
          <small role="status"
            >{stopping
              ? tr('Отмена…')
              : !mb(id)
                ? tr('Подготовка окружения…')
                : progress + '%'}</small
          >
          <progress max="100" value={mb(id) ? progress : undefined}></progress>
        {/if}
      </div>
      {#if pending === id}
        <button
          class="secondary"
          disabled={stopping}
          onclick={() => {
            stopping = true;
            invoke('cancel_pack').catch(report);
          }}>{tr('Отменить')}</button
        >
      {:else}
        <div class="choices">
          {#if m.mb && !chosen && (ready || sizes[id])}
            <button
              class="plain danger"
              aria-label={tr('Удалить модель') + ' ' + m.name}
              title={tr('Удалить модель')}
              disabled={blocked || installing}
              onclick={() => remove(id)}
              >{#if removing === id}{tr('Удалить?')}{:else}<Trash2 size={15} />{/if}</button
            >
          {/if}
          {#if !ready}
            <button class="secondary" disabled={blocked || installing} onclick={() => install(id)}
              ><Download size={14} />{mb(id) ? tr('Продолжить') : tr('Установить')}</button
            >
          {:else if chosen}<span><Check size={15} />{tr('Выбрана')}</span>
          {:else}<button
              class="secondary"
              disabled={blocked || installing}
              onclick={() => {
                removing = '';
                error = '';
                save({ engine: id }).catch(report);
              }}>{tr('Выбрать')}</button
            >{/if}
        </div>
      {/if}
    </div>
  {/each}
  <small
    >{tr(
      'При первой установке Sona также загрузит Python и библиотеки. Распознавание работает локально.',
    )}</small
  >
  <div class="test">
    <div>
      <strong>{tr('Проверка скорости')}</strong>
      {#if live.trial && blocked}<small role="status"
          >{live.phase === 'recording' ? tr('Говори…') : tr('Подожди…')} {live.seconds} s</small
        >
      {:else if live.usedModel && live.text}<small
          >{models.find((m) => m.value === live.usedModel)?.name ?? live.usedModel} · {live.seconds} s
          {#if live.startMs}
            · {tr('Запуск микрофона')} {live.startMs} ms{/if}
          · {tr('После остановки')}
          {live.finishMs} ms</small
        >
      {:else}<small>{tr('Скажи фразу до 20 секунд. Проба не попадёт в историю.')}</small>{/if}
      {#if live.trial && live.note}<small>{tr(live.note)}</small>{/if}
    </div>
    {#if live.trial && blocked}<button
        class="secondary"
        disabled={live.phase !== 'recording'}
        onclick={() => record('stop').catch(report)}>{tr('Завершить')}</button
      >
    {:else}<button
        class="secondary"
        disabled={blocked || installing}
        onclick={() => record('trial').catch(report)}><Timer size={15} />{tr('Начать тест')}</button
      >{/if}
  </div>
  {#if error}<p class="error" role="alert">{tr(error)}</p>{/if}
</dialog>

<style>
  dialog {
    width: min(610px, 92vw);
    max-height: 92vh;
    overflow: auto;
  }
  p,
  small {
    font-size: 13px;
    color: var(--muted);
    display: block;
  }
  dialog > small {
    margin-top: 12px;
  }
  .choices,
  .choices span,
  .test {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .choices span,
  small span {
    color: var(--accent);
  }
  .test {
    justify-content: space-between;
    margin-top: 18px;
    background: var(--canvas);
    padding: 14px;
    border-radius: 12px;
  }
  progress {
    accent-color: var(--accent);
    height: 6px;
    max-width: 180px;
  }
  .error {
    color: var(--danger);
  }
</style>
