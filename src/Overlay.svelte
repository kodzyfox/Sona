<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import { initial, subscribe, snapshot } from './data';
  import Pill from './Pill.svelte';
  let live = $state(initial),
    selfTest = $state(false);
  import { applyPalette, paletteFor } from './palettes';
  const theme = $derived(paletteFor(live.palette));
  $effect(() => applyPalette(theme));
  let reported = false;
  $effect(() => {
    if (selfTest && !reported && live.phase === 'idle' && document.querySelector('.mini')) {
      reported = true;
      invoke('ui_ready', { component: 'overlay' });
    }
  });
  onMount(() => {
    const off = subscribe((s) => (live = s));
    off.then(snapshot).then((s) => {
      live = s.live;
      selfTest = s.selfTest;
    });
    return () => {
      off.then((f) => f());
    };
  });
</script>

{#if live.external || selfTest}
  {#key live.serial}
    <div class={['dock', { leaving: live.phase === 'idle' && !selfTest, note: !!live.note }]}>
      <Pill {live} />
    </div>
  {/key}
{/if}

<style>
  .dock {
    width: 100%;
    height: 100%;
    display: grid;
    place-items: center;
  }
  .leaving {
    animation: retract 0.19s 0.49s ease-in both;
  }
  .leaving.note {
    animation-delay: 2.55s;
  }
  @keyframes retract {
    from {
      opacity: 1;
      transform: none;
    }
    to {
      opacity: 0;
      transform: translateY(6px) scale(0.84);
    }
  }
</style>
