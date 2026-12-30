<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { ArrowUpRight } from '@lucide/svelte';
  let {
    scoped,
    full,
    access,
    refresh,
  }: { scoped: boolean; full: boolean; access: boolean; refresh: () => Promise<void> } = $props();
  let pending = $state(false),
    message = $state('');
  async function request(all: boolean) {
    pending = true;
    message = '';
    try {
      const result = await invoke<number>('request_access', { all });
      if (result === 2) return;
      await refresh();
      message =
        result === 1
          ? 'macOS сообщает о доступе к выбранному приложению.'
          : scoped
            ? all
              ? 'Полный доступ не подтверждён. macOS может не показать запрос. См. инструкцию ниже.'
              : 'Доступ не подтверждён. Проверь режим для этого приложения в настройках macOS.'
            : 'Если запрос не появился, включи Sona в «Универсальном доступе» в настройках macOS.';
    } catch (e) {
      message = String(e);
    } finally {
      pending = false;
    }
  }
</script>

<div class="permissions">
  <small role="status"
    >{full
      ? 'Разрешён доступ ко всем приложениям.'
      : access
        ? 'Выборочный доступ. Разрешение на вставку проверяется для каждого приложения отдельно.'
        : 'Доступ не подтверждён. Пока текст копируется в буфер.'}</small
  >
  {#if !full}
    {#if scoped}
      <small
        >В настройках macOS нажми ⓘ рядом с Sona. Для вставки без запроса выбери «Всегда» у нужного
        приложения. Если оставить «Только по запросу», macOS может попросить подтверждение.</small
      >
    {/if}
    <div class="actions">
      {#if scoped}<button class="link access" disabled={pending} onclick={() => request(false)}
          >Выбрать приложение…</button
        >{/if}
      <button class="link access" disabled={pending} onclick={() => request(true)}
        >Запросить доступ ко всем приложениям</button
      >
    </div>
    <small>Полный доступ позволяет управлять Mac и всеми приложениями.</small>
  {/if}
  {#if message && !full}<small role="status">{message}</small>{/if}
  {#if scoped && !full}
    <details>
      <summary>Как включить управление Mac и всеми приложениями?</summary>
      <small
        >При добавлении Sona через «+» в разделе «Обход защиты системы и приложений» ищи «Обойти
        защиту системы». Выбор всех приложений в списке сохраняет выборочный режим.</small
      >
      <small
        >Если нужно добавить Sona заново, удаление через «−» сбросит её текущие разрешения в этом
        разделе.</small
      >
    </details>
  {/if}
  <div class="actions">
    <button class="link" onclick={() => invoke('open_access').catch((e) => (message = String(e)))}
      >Настройки macOS <ArrowUpRight size={14} /></button
    >
    <button
      class="link"
      disabled={pending}
      onclick={async () => {
        try {
          await refresh();
          message = 'Статус обновлён.';
        } catch (e) {
          message = String(e);
        }
      }}>Проверить доступ</button
    >
  </div>
</div>

<style>
  .permissions {
    display: grid;
    gap: 6px;
    margin: 10px 0 16px;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 20px;
  }
  .actions button {
    min-height: 28px;
    margin: 0;
    text-align: left;
  }
  summary {
    cursor: pointer;
    font-size: 13px;
    color: var(--accent);
  }
  details small {
    display: block;
    margin-top: 6px;
  }
  small {
    color: var(--muted);
    line-height: 1.45;
  }
</style>
