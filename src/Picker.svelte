<script lang="ts">
  import { tick, type Snippet } from 'svelte';
  import { Check, ChevronDown } from '@lucide/svelte';
  type Option = { value: string; name: string };
  let {
    label,
    options,
    value,
    choose,
    disabled = false,
    children,
    refresh,
    secondary,
  }: {
    label: string;
    options: Option[];
    value: string;
    choose: (s: string) => Promise<void>;
    disabled?: boolean;
    children?: Snippet;
    refresh?: () => void;
    secondary?: string;
  } = $props();
  let open = $state(false),
    above = $state(false);
  let container: HTMLDivElement, trigger: HTMLButtonElement;
  let menu = $state<HTMLDivElement>();
  const name = $derived(options.find((o) => o.value === value)?.name ?? value);
  $effect(() => {
    if (disabled) open = false;
  });
  function dismiss(focus = false) {
    open = false;
    if (focus) trigger.focus({ preventScroll: true });
  }
  async function toggle() {
    if (open) {
      dismiss(true);
      return;
    }
    refresh?.();
    const rect = trigger.getBoundingClientRect();
    above = innerHeight - rect.bottom < 200 && rect.top > innerHeight - rect.bottom;
    open = true;
    await tick();
    menu?.querySelector<HTMLButtonElement>('[aria-checked=true]')?.focus({ preventScroll: true });
    menu
      ?.querySelector<HTMLButtonElement>('[aria-checked=true]')
      ?.scrollIntoView({ block: 'nearest' });
  }
  function key(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      dismiss(true);
      return;
    }
    const keys = ['ArrowDown', 'ArrowUp', 'Home', 'End'];
    if (!keys.includes(e.key)) return;
    e.preventDefault();
    if (!menu) return;
    const buttons = Array.from(menu.querySelectorAll('button'));
    const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
    const next =
      e.key === 'Home'
        ? 0
        : e.key === 'End'
          ? buttons.length - 1
          : (index + (e.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length;
    buttons[next]?.focus();
  }
  function outside(e: Event) {
    if (open && !container.contains(e.target as Node)) dismiss();
  }
</script>

<svelte:window onpointerdown={outside} onfocusin={outside} onblur={() => dismiss()} />
<div class="picker" bind:this={container}>
  <button
    class="pick-trigger"
    bind:this={trigger}
    aria-haspopup="menu"
    aria-expanded={open}
    aria-label={label + ', ' + name}
    title={label + ' · ' + name}
    {disabled}
    onclick={toggle}
  >
    {@render children?.()}<span>{secondary || name}</span><ChevronDown size={14} />
  </button>
  {#if open}
    <div bind:this={menu} class={['pick-list', { above }]} role="menu" aria-label={label}>
      {#each options as opt (opt.value)}
        <button
          role="menuitemradio"
          aria-checked={opt.value === value}
          tabindex="-1"
          onkeydown={key}
          onclick={() => {
            dismiss(true);
            if (opt.value !== value) void choose(opt.value);
          }}
        >
          <span>{opt.name}</span>{#if opt.value === value}<Check size={16} />{/if}
        </button>
      {/each}
    </div>
  {/if}
</div>
