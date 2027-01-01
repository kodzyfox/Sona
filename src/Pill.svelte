<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { tr } from './locale.svelte';

  import { X, Check, LoaderCircle, Mic, CircleAlert } from '@lucide/svelte';
  import { duration, record, type Live } from './data';
  let {
    live,
    preview = false,
    start,
    sample = false,
  }: { live: Live; preview?: boolean; sample?: boolean; start?: () => void } = $props();
  const ready = $derived(preview && live.phase === 'idle');
  const done = $derived(!preview && live.phase === 'idle');
  const recording = $derived(live.phase === 'recording');
  const finishing = $derived(live.phase === 'finishing');
  const message = $derived(tr(live.note) || (live.text ? tr('Готово') : tr('Отменено')));
  const success = $derived(!!live.text && (!live.note || live.note === 'Текст скопирован'));
  const glow = $derived(live.glow !== false);
  let samples = $state<number[]>([]);
  let strength = $state(0);
  let history: number[] = [];
  let previous = -1,
    envelope = 0;
  $effect(() => {
    if (sample) {
      strength = 0.8;
      samples = [
        0.14, 0.28, 0.44, 0.74, 0.95, 0.62, 0.37, 0.14, 0.04, 0.1, 0.4, 0.76, 0.94, 0.8, 0.9, 0.69,
        0.77, 0.34, 0.2, 0.05, 0.12, 0.09, 0.04, 0.02,
      ];
      return;
    }
    const s = live;
    if (previous !== s.serial || s.phase !== 'recording') {
      history = [];
      envelope = 0;
      previous = s.serial;
    }
    const value = s.phase === 'recording' ? Math.min(1, Math.sqrt(Math.max(0, s.level))) : 0;
    envelope += (value - envelope) * (value > envelope ? 0.76 : 0.33);
    history.unshift(envelope);
    history.length = Math.min(history.length, 24);
    strength = Math.max(envelope, (history[1] ?? 0) * 0.68, (history[2] ?? 0) * 0.42);
    samples = history.slice();
  });
</script>

<div
  class={[
    'mini',
    { done, glow, preview, sample, brief: done && !live.note, long: done && message.length > 32 },
  ]}
  style:--power={strength}
  style:--tint={strength * 65 + '%'}
>
  <div class="surface">
    {#if done}
      <div class="notice" role="status">
        {#if success}<Check size={17} />{:else if live.note}<CircleAlert size={16} />{/if}
        <span>{message}</span>
      </div>
    {:else if ready}
      <button class="trial" onclick={start}><Mic size={17} />{tr('Пробная диктовка')}</button>
    {:else}
      <button
        class="round cancel"
        aria-label={tr('Отменить')}
        title={tr('Отменить')}
        disabled={finishing}
        onclick={() => record('cancel')}><X size={17} /></button
      >
      {#if recording}
        <div class="signal" aria-hidden="true">
          {#each Array(24) as _, i}
            <i
              style:--mix={(i / 23) * 100 + '%'}
              style:--height={3.2 +
                (samples[23 - i] ?? 0) * 28 * (0.32 + 0.68 * Math.sin((Math.PI * (i + 1)) / 25)) +
                'px'}
            ></i>
          {/each}
        </div>
        <button
          class="handle"
          disabled={preview}
          title={tr('Перетащить панель')}
          onmousedown={(e) => {
            if (!preview && e.button === 0) void invoke('drag_panel');
          }}><time>{duration(live.seconds)}</time></button
        >
      {:else}
        <span class="phase" role="status"
          >{finishing ? tr('Распознавание…') : tr('Подключение…')}</span
        >
      {/if}
      {#if finishing}<span class="round"><LoaderCircle class="animate-spin" size={18} /></span>
      {:else}
        <button
          class="round stop"
          aria-label={tr('Завершить')}
          title={tr('Завершить')}
          onclick={() => record('stop')}><i></i></button
        >
      {/if}
    {/if}
  </div>
</div>

<style>
  .mini {
    --rim: linear-gradient(
      112deg,
      var(--highlight),
      var(--accent) 22%,
      var(--secondary) 67%,
      var(--accent)
    );
    width: 264px;
    height: 56px;
    padding: 1px;
    border-radius: 40px;
    position: relative;
    isolation: isolate;
    flex: none;
    background: linear-gradient(#57565e, #29282e);
    box-shadow:
      0 5px 13px #05050b36,
      0 1px 3px #0003;
    transition:
      width 0.27s cubic-bezier(0.2, 0.8, 0.2, 1),
      height 0.22s;
    color: #fff;
  }
  .mini:not(.preview) {
    animation: emerge 0.38s cubic-bezier(0.18, 0.86, 0.27, 1.08) both;
  }
  .mini::before,
  .mini::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    pointer-events: none;
    background: var(--rim);
    background-size: 154% 100%;
    background-position: var(--tint) 50%;
    z-index: -1;
    opacity: 0;
    transition:
      opacity 0.14s,
      transform 0.15s,
      background-position 0.4s ease-out;
  }
  .glow::before {
    opacity: calc(0.34 + 0.66 * var(--power));
  }
  .glow::after {
    opacity: calc(0.13 + 0.65 * var(--power));
    transform: scale(calc(1 + 0.014 * var(--power)), calc(1 + 0.12 * var(--power)));
    filter: blur(8px);
  }
  .surface {
    height: 100%;
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 8px;
    border-radius: inherit;
    overflow: hidden;
    background:
      radial-gradient(
        ellipse at 42% 140%,
        color-mix(in srgb, var(--panel), var(--secondary) 14%) 0%,
        transparent 55%
      ),
      linear-gradient(175deg, var(--panel), var(--canvas) 66%);
    box-shadow:
      inset 0 1px 0 #ffffff15,
      inset 0 -1px 0 #0008;
  }
  .round {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: #e4e3ea;
    flex: none;
  }
  .cancel {
    background: linear-gradient(160deg, var(--edge), var(--raised));
    box-shadow:
      inset 0 0 0 1px #ffffff12,
      0 1px 2px #0005;
  }
  .stop {
    background: linear-gradient(
      155deg,
      var(--highlight),
      var(--accent) 58%,
      color-mix(in srgb, var(--accent), black 9%)
    );
    box-shadow:
      inset 0 1px 1px var(--highlight),
      0 1px 5px #0005;
  }
  .stop i {
    background: var(--on-accent);
    border-radius: 3px;
    width: 12px;
    height: 12px;
  }
  .surface button:hover {
    filter: brightness(1.16);
  }
  .surface button:active {
    transform: scale(0.92);
  }
  .surface button:focus-visible {
    outline-offset: -2px;
    outline-color: white;
  }
  time {
    font:
      560 14px/1 'Inter Variable',
      system-ui,
      sans-serif;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.03em;
    min-width: 41px;
  }
  .signal {
    display: flex;
    justify-content: space-between;
    align-items: center;
    width: 97px;
    height: 34px;
  }
  .signal i {
    width: 2.55px;
    border-radius: 4px;
    background: color-mix(in srgb, var(--accent), var(--secondary) var(--mix));
    height: var(--height);
    transition: height 0.073s linear;
  }
  .phase,
  .notice {
    font-size: 13px;
    font-weight: 510;
    color: #e3e3ed;
  }
  .notice,
  .trial {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
  }
  .notice {
    text-align: center;
    line-height: 1.24;
  }
  .notice span {
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    -webkit-box-orient: vertical;
    overflow-wrap: anywhere;
  }
  .trial {
    font-size: 14px;
    font-weight: 540;
    height: 100%;
    border-radius: inherit;
  }
  .trial :global(svg),
  .notice :global(svg) {
    color: var(--accent);
  }
  .done {
    width: 230px;
    height: 46px;
  }
  .done.brief {
    width: 144px;
  }
  .done.long {
    width: 280px;
    height: 82px;
    padding: 1px;
  }
  .done.long .surface {
    padding: 0 20px;
  }
  @keyframes emerge {
    0% {
      opacity: 0;
      transform: translateY(7px) scale(0.3);
      clip-path: inset(0 39% round 50px);
    }
    62% {
      opacity: 1;
      transform: translateY(-1px) scale(1.025, 1.03);
    }
    100% {
      opacity: 1;
      transform: none;
      clip-path: inset(-27px round 54px);
    }
  }
  .handle:enabled {
    cursor: grab;
    height: 38px;
  }
  .handle:active {
    cursor: grabbing;
  }
  .notice :global(svg path) {
    stroke-dasharray: 30;
    animation: draw 0.32s ease-out both;
  }
  @keyframes draw {
    from {
      stroke-dashoffset: 30;
    }
    to {
      stroke-dashoffset: 0;
    }
  }
  .phase,
  .notice,
  .signal {
    animation: land 0.18s ease-out both;
  }
  @keyframes land {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .mini:not(.sample) .signal i {
      height: calc(3px + 18px * var(--power));
    }
    .glow::after {
      transform: none;
      opacity: 0.22;
    }
    .glow::before {
      opacity: 0.58;
    }
  }
</style>
