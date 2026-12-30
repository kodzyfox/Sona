<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { record, type Prefs, type Live } from './data';
  import { Check, ArrowRight, ShieldCheck } from '@lucide/svelte';
  import Pill from './Pill.svelte';
  import logo from './icon.svg';
  let {
    live,
    prefs,
    active,
    saving,
    finish,
    mic,
    language,
    hotkey,
    permissions,
    needsAccess,
  }: {
    live: Live;
    prefs: Prefs;
    active: boolean;
    saving: boolean;
    finish: () => Promise<void>;
    mic: Snippet;
    language: Snippet;
    hotkey: Snippet;
    permissions: Snippet;
    needsAccess: boolean;
  } = $props();
  let modal: HTMLDialogElement;
  let step = $state(0),
    error = $state(''),
    trying = $state(false);
  let ready = $derived(!active && live.phase === 'idle');
  const titles = ['Настроим Sona', 'Проверь свой голос', 'Диктуй в любом окне'];
  onMount(() => {
    modal.showModal();
  });
  async function close() {
    if (active || saving) return;
    try {
      await finish();
    } catch (e) {
      error = String(e);
    }
  }
  async function test() {
    if (!ready) return;
    trying = true;
    error = '';
    try {
      await record('trial');
    } catch (e) {
      error = String(e);
    }
  }
  function escape(e: Event) {
    e.preventDefault();
    if (document.querySelectorAll('dialog[open]').length > 1) return;
    if (active) void record('cancel');
    else void close();
  }
</script>

<dialog class="welcome" bind:this={modal} aria-labelledby="welcome-title" oncancel={escape}>
  <div class="steps">
    <img alt="" src={logo} width="44" height="44" />
    <span>Шаг {step + 1} из 3</span>
    {#each [0, 1, 2] as mark}<i class={{ marked: step >= mark }}></i>{/each}
  </div>
  <h1 id="welcome-title">{titles[step]}</h1>
  {#if step === 0}
    <p>Выбери микрофон и язык. Их можно поменять прямо в окне диктовки.</p>
    <div class="option"><strong>Микрофон</strong>{@render mic()}</div>
    <div class="option"><strong>Язык речи</strong>{@render language()}</div>
    <p class="privacy"><ShieldCheck size={16} />Речь обрабатывается на устройстве.</p>
  {:else if step === 1}
    <p>
      Нажми на микрофон и скажи пару слов. Заверши запись квадратной кнопкой. Проба длится до 20
      секунд и не попадёт в историю.
    </p>
    <div class="demo">
      {#if ready || (live.trial && active)}
        <Pill preview live={{ ...live, glow: prefs.glow }} start={test} />
      {:else if live.phase === 'failed'}<span>{live.note}</span>
      {:else}{live.phase === 'loading' ? 'Загрузка модели…' : 'Заверши текущую диктовку.'}{/if}
    </div>
    {#if trying && live.trial}<p role="status" class="trial-output">
        {live.text || live.note || (active ? 'Слушаю…' : 'Попробуй ещё раз.')}
      </p>{/if}
  {:else}
    <p>
      Поставь курсор в поле ввода и {prefs.hold || prefs.shortcut === 'Fn'
        ? 'удерживай выбранные клавиши во время диктовки.'
        : 'нажми сочетание, чтобы начать запись. Повторное нажатие её завершит.'}
    </p>
    {@render hotkey()}
    {#if needsAccess}
      {@render permissions()}
    {:else}
      <p class="privacy">
        {prefs.paste
          ? 'После остановки диктовки текст появится в активном поле. Если вставка недоступна, Sona скопирует текст.'
          : 'Результат можно будет вставить из буфера обмена.'}
      </p>
    {/if}
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="dialog-actions">
    {#if step < 2}<button class="plain" disabled={saving || active} onclick={close}
        >Пропустить</button
      >{/if}
    {#if step > 0}<button class="secondary" disabled={saving || active} onclick={() => step--}
        >Назад</button
      >{/if}
    <button
      class="primary"
      disabled={saving || active}
      onclick={() => (step < 2 ? step++ : close())}
    >
      {#if step === 2}Готово <Check size={16} />{:else}Далее <ArrowRight size={15} />{/if}
    </button>
  </div>
</dialog>

<style>
  .welcome {
    width: min(482px, 94%);
    padding: 26px 30px 28px;
    overflow: visible;
  }
  .steps,
  .privacy {
    display: flex;
    align-items: center;
    gap: 5px;
    color: var(--muted);
    font-size: 12px;
  }
  .steps span {
    margin-left: auto;
    margin-right: 6px;
  }
  .steps i {
    width: 18px;
    height: 4px;
    border-radius: 4px;
    background: var(--edge);
  }
  .steps .marked {
    background: var(--accent);
  }
  h1 {
    margin-top: 22px;
    letter-spacing: -0.03em;
  }
  p {
    margin: 8px 0 16px;
  }
  .privacy {
    gap: 7px;
    font-size: 13px;
    margin: 17px 0;
  }
  .dialog-actions {
    margin-top: 27px;
  }
  .dialog-actions .plain {
    margin-right: auto;
    margin-left: -7px;
  }
  .demo {
    height: 106px;
    display: grid;
    place-items: center;
  }
  .trial-output {
    max-height: 80px;
    overflow: auto;
    text-align: center;
    user-select: text;
  }
</style>
