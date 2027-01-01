<script lang="ts">
  import { tr, ui } from './locale.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { ArrowUpRight } from '@lucide/svelte';
  let {
    scoped,
    full,
    access,
    refresh,
  }: { scoped: boolean; full: boolean; access: boolean; refresh: () => Promise<void> } = $props();
  let editors = $state<[string, boolean][]>([]);
  let pending = $state(false),
    message = $state('');
  async function request(all: boolean) {
    pending = true;
    editors = [];
    message = '';
    try {
      const result = await invoke<number>('request_access', { all, english: ui.language === 'en' });
      if (result === 2) return;
      await refresh();
      message =
        result === 1
          ? tr('macOS сообщает о доступе к выбранному приложению.')
          : scoped
            ? all
              ? tr(
                  'Полный доступ не подтверждён. macOS может не показать запрос. См. инструкцию ниже.',
                )
              : tr('Доступ не подтверждён. Проверь режим для этого приложения в настройках macOS.')
            : tr(
                'Если запрос не появился, включи Sona в «Универсальном доступе» в настройках macOS.',
              );
    } catch (e) {
      message = tr(String(e));
    } finally {
      pending = false;
    }
  }
</script>

<div class="permissions">
  <small role="status"
    >{full
      ? tr('Разрешён доступ ко всем приложениям.')
      : access
        ? tr(
            'Выборочный доступ. Разрешение на вставку проверяется для каждого приложения отдельно.',
          )
        : tr('Доступ не подтверждён. Пока текст копируется в буфер.')}</small
  >
  {#if !full}
    {#if scoped}
      <small
        >{tr(
          'В настройках macOS нажми ⓘ рядом с Sona. Для вставки без запроса выбери «Всегда» у нужного приложения. Если оставить «Только по запросу», macOS может попросить подтверждение.',
        )}</small
      >
    {/if}
    <div class="actions">
      {#if scoped}<button class="link access" disabled={pending} onclick={() => request(false)}
          >{tr('Выбрать приложение…')}</button
        >{/if}
      <button class="link access" disabled={pending} onclick={() => request(true)}
        >{tr('Запросить доступ ко всем приложениям')}</button
      >
    </div>
    <small>{tr('Полный доступ позволяет управлять Mac и всеми приложениями.')}</small>
  {/if}
  {#if message && !full}<small role="status">{message}</small>{/if}
  {#if scoped && !full}
    <details>
      <summary>{tr('Как включить управление Mac и всеми приложениями?')}</summary>
      <small
        >{tr(
          'При добавлении Sona через «+» в разделе «Обход защиты системы и приложений» ищи «Обойти защиту системы». Выбор всех приложений в списке сохраняет выборочный режим.',
        )}</small
      >
      <small
        >{tr(
          'Если нужно добавить Sona заново, удаление через «−» сбросит её текущие разрешения в этом разделе.',
        )}</small
      >
    </details>
  {/if}
  <div class="actions">
    <button class="link" onclick={() => invoke('open_access').catch((e) => (message = String(e)))}
      >{tr('Настройки macOS')} <ArrowUpRight size={14} /></button
    >
    <button
      class="link"
      disabled={pending}
      onclick={async () => {
        try {
          pending = true;
          editors = [];
          await refresh();
          if (scoped) editors = await invoke<[string, boolean][]>('editor_status');
          message = tr('Статус обновлён.');
        } catch (e) {
          message = tr(String(e));
        } finally {
          pending = false;
        }
      }}>{tr('Проверить доступ')}</button
    >
  </div>
  {#if !full && editors.length}
    <div role="status">
      {#each editors as [name, allowed]}
        <small class="editor"
          >{name}
          <span>{allowed ? tr('Доступ разрешён.') : tr('Доступ не подтверждён.')}</span></small
        >
      {/each}
    </div>
  {/if}
</div>

<style>
  .editor {
    display: flex;
    justify-content: space-between;
    padding: 4px 0;
  }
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
