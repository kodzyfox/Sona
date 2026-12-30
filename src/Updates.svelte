<script lang="ts">
  import { Channel, invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import { tr } from './locale.svelte';
  import logo from './icon.svg';

  let {
    automatic,
    blocked,
    running,
    version,
  }: { automatic: boolean; blocked: boolean; running: boolean; version: string } = $props();
  let modal: HTMLDialogElement;
  let checking = $state(false),
    installing = $state(false),
    progress = $state(0);
  let available = $state(''),
    problem = $state(''),
    pending = $state(false);
  let lastCheck = 0;
  let manual = false;

  function automaticCheck() {
    if (automatic && Date.now() - lastCheck > 60000) void check(false);
  }
  onMount(() => {
    automaticCheck();
    const off = listen('check-updates', () => check(true));
    const reopen = listen('main-opened', automaticCheck);
    return () => {
      void off.then((f) => f());
      void reopen.then((f) => f());
    };
  });
  $effect(() => {
    if (!pending || blocked || (running && !manual)) return;
    // Wait for an editor, onboarding or language pack dialog to close.
    const other = document.querySelector('dialog[open]');
    if (other && other !== modal) {
      const again = () => {
        pending = false;
        queueMicrotask(() => (pending = true));
      };
      other.addEventListener('close', again, { once: true });
      return () => other.removeEventListener('close', again);
    }
    pending = false;
    if (!modal.open) modal.showModal();
  });
  export async function check(requested = true) {
    if (installing) return;
    if (requested) {
      manual = true;
      pending = true;
    }
    if (checking) return;
    manual = requested;
    lastCheck = Date.now();
    checking = true;
    problem = '';
    available = '';
    try {
      available = (await invoke<string | null>('check_update')) || '';
      if (available && !manual && automatic) pending = true;
    } catch (e) {
      problem = String(e);
    } finally {
      checking = false;
    }
  }
  async function install() {
    if (running || installing || !available) return;
    installing = true;
    problem = '';
    progress = 0;
    const channel = new Channel<number>();
    channel.onmessage = (n) => (progress = n);
    try {
      await invoke('install_update', { version: available, progress: channel });
    } catch (e) {
      problem = String(e);
      installing = false;
    }
  }
  const error = $derived.by(() => {
    if (problem === 'busy') return tr('Сначала заверши диктовку или загрузку языкового пакета.');
    if (problem === 'unpublished') return tr('Список обновлений пока недоступен на GitHub.');
    if (problem === 'platform') return tr('Для этой системы пока нет новой сборки.');
    if (problem === 'install')
      return tr('Не удалось скачать, проверить или установить обновление.');
    if (problem === 'invalid') return tr('Данные обновления не прошли проверку.');
    return tr('Не удалось проверить обновления. Проверь подключение к GitHub.');
  });
</script>

<dialog
  bind:this={modal}
  aria-labelledby="update-title"
  oncancel={(e) => {
    if (installing) e.preventDefault();
  }}
>
  <header>
    <img alt="" src={logo} width="48" height="48" />
    <div>
      <h2 id="update-title">
        {checking
          ? tr('Проверка обновлений…')
          : available
            ? tr('Доступна Sona ') + available
            : tr('Обновления')}
      </h2>
      <small>Sona {version} · by Kodzy</small>
    </div>
  </header>
  <div role="status">
    {#if installing}
      <p>
        {progress === 100
          ? tr('Проверка подписи и установка…')
          : tr('Загрузка обновления…') + (progress ? ' ' + progress + '%' : '')}
      </p>
      <progress max="100" value={progress || undefined}></progress>
    {:else if problem}<p>{error}</p>
    {:else if checking}<p>GitHub · kodzyfox/Sona</p>
    {:else if available}
      <p>
        {running
          ? tr('Заверши диктовку перед установкой.')
          : tr('Sona скачает обновление с GitHub, проверит подпись и перезапустится.')}
      </p>
    {:else}<p>{tr('Установлена последняя версия Sona.')}</p>{/if}
  </div>
  {#if !installing}
    <div class="dialog-actions">
      <button class="secondary" onclick={() => modal.close()}
        >{available ? tr('Позже') : tr('Закрыть')}</button
      >
      {#if problem}<button class="primary" onclick={() => check()}>{tr('Повторить')}</button>
      {:else if available}<button class="primary" disabled={running} onclick={install}
          >{tr('Установить')}</button
        >{/if}
    </div>
  {/if}
</dialog>

<style>
  header {
    display: flex;
    height: auto;
    justify-content: flex-start;
    align-items: center;
    gap: 14px;
    margin-bottom: 18px;
  }
  h2 {
    font-size: 18px;
    line-height: 1.35;
    overflow-wrap: anywhere;
    margin: 0 0 3px;
  }
  small {
    color: var(--soft);
  }
  progress {
    width: 100%;
    accent-color: var(--accent);
  }
</style>
