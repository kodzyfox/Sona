<script lang="ts">
  import { tr } from './locale.svelte';

  import { Check, ChevronRight, Sun, Moon, X } from '@lucide/svelte';
  import { initial, type Prefs } from './data';
  import { palettes, paletteFor, type Palette } from './palettes';
  import Pill from './Pill.svelte';

  let {
    theme,
    glow,
    disabled,
    save,
  }: {
    theme: Palette;
    glow: boolean;
    disabled: boolean;
    save: (change: Partial<Prefs>) => Promise<void>;
  } = $props();

  let dialog: HTMLDialogElement;
  let choice = $state('');
  let light = $state(false);
  let error = $state('');
  let pending = $state(false);
  const draft = $derived(paletteFor(choice));
  function open() {
    choice = theme.id;
    error = '';
    light = false;
    dialog.showModal();
  }
  async function apply() {
    if (pending || disabled) return;
    pending = true;
    try {
      if (choice !== theme.id) await save({ palette: choice });
      dialog.close();
    } catch (e) {
      error = tr(String(e));
    } finally {
      pending = false;
    }
  }
</script>

{#snippet swatch(p: Palette)}
  <span class="swatch" aria-hidden="true">
    {#each [p.canvas, p.panel, p.accent, p.secondary] as color}
      <i style:background={color}></i>
    {/each}
  </span>
{/snippet}
<div class="option">
  <strong>{tr('Цветовая палитра')}</strong>
  <button
    class="secondary"
    {disabled}
    aria-haspopup="dialog"
    aria-label={tr('Цветовая палитра, ') + theme.name}
    onclick={open}
  >
    {@render swatch(theme)}
    {theme.name}
    <ChevronRight size={14} />
  </button>
</div>

<dialog
  bind:this={dialog}
  class="theme-preview"
  aria-labelledby="palette-title"
  style:--canvas={draft.canvas}
  style:--panel={draft.panel}
  style:--accent={draft.accent}
  style:--secondary={draft.secondary}
  oncancel={(e) => {
    if (pending) e.preventDefault();
  }}
>
  <div class="line">
    <h2 id="palette-title">{tr('Цветовая палитра')}</h2>
    <button
      class="icon"
      aria-label={tr('Закрыть')}
      disabled={pending}
      onclick={() => dialog.close()}><X size={18} /></button
    >
  </div>
  <div class={['stage', { light }]}>
    <div inert>
      <Pill sample preview live={{ ...initial, phase: 'recording', seconds: 8, glow }} />
    </div>
    <button
      class="icon"
      aria-label={tr('Светлый фон предпросмотра')}
      aria-pressed={light}
      title={light ? tr('Посмотреть на тёмном фоне') : tr('Посмотреть на светлом фоне')}
      onclick={() => (light = !light)}
    >
      {#if light}<Moon size={16} />{:else}<Sun size={16} />{/if}
    </button>
  </div>
  <fieldset disabled={pending}>
    <legend class="sr-only">{tr('Палитра приложения')}</legend>
    {#each palettes as p}
      <label class={{ selected: choice === p.id }}>
        <input type="radio" name="palette" value={p.id} bind:group={choice} />
        {@render swatch(p)}
        {p.name}
        {#if choice === p.id}<Check size={16} />{/if}
      </label>
    {/each}
  </fieldset>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="dialog-actions">
    <button class="secondary" disabled={pending} onclick={() => dialog.close()}
      >{tr('Отмена')}</button
    >
    <button class="primary" disabled={disabled || pending} onclick={apply}>{tr('Применить')}</button
    >
  </div>
</dialog>

<style>
  dialog.theme-preview {
    width: min(566px, 94vw);
    padding: 18px 22px 22px;
  }
  .swatch {
    display: inline-flex;
    margin-right: 4px;
    padding-left: 3px;
  }
  .swatch i {
    width: 17px;
    height: 17px;
    border-radius: 50%;
    margin-left: -3px;
    border: 1px solid #ffffff36;
    box-shadow: 0 0 0 1px #0002;
  }
  .stage {
    position: relative;
    display: grid;
    place-items: center;
    height: 112px;
    border-radius: 13px;
    background: var(--canvas);
    margin-bottom: 16px;
    border: 1px solid var(--line);
  }
  .stage.light {
    background: #f5f5f7;
  }
  .stage button {
    position: absolute;
    right: 10px;
    top: 10px;
  }
  .light button {
    color: #424248;
  }
  .light button:hover {
    background: #0001;
  }
  fieldset {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 7px;
  }
  label {
    display: flex;
    align-items: center;
    gap: 7px;
    position: relative;
    margin: 0;
    height: 44px;
    padding: 0 12px;
    cursor: pointer;
    background: var(--raised);
    border-radius: 10px;
    color: var(--soft);
    border: 1px solid transparent;
  }
  label:hover {
    background: var(--hover);
  }
  label.selected {
    background: color-mix(in srgb, var(--accent) 10%, var(--panel));
    border-color: var(--accent);
    color: var(--text);
  }
  label :global(svg) {
    margin-left: auto;
    color: var(--accent);
  }
  label input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
    cursor: pointer;
    margin: 0;
  }
  label:has(input:focus-visible) {
    outline: 2px solid var(--text);
    outline-offset: 1px;
  }
  @media (max-height: 630px) {
    .stage {
      height: 94px;
      margin-bottom: 12px;
    }
    label {
      height: 40px;
    }
    .dialog-actions {
      margin-top: 16px;
    }
  }
</style>
