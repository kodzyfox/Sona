<script lang="ts">
  import { onMount } from 'svelte';
  import type { Live } from './data';
  import type { Palette } from './palettes';
  let { live, theme }: { live: Live; theme: Palette } = $props();
  let canvas: HTMLCanvasElement;
  let width = $state(0),
    height = $state(0),
    scale = $state(1),
    reduce = $state(false);
  const recent: number[] = [];
  let previous = false;

  onMount(() => {
    const mq = matchMedia('(prefers-reduced-motion: reduce)');
    const resize = () => {
      reduce = mq.matches;
      scale = window.devicePixelRatio || 1;
      width = canvas.clientWidth;
      height = canvas.clientHeight;
    };
    const observer = new ResizeObserver(resize);
    observer.observe(canvas);
    resize();
    mq.addEventListener('change', resize);
    window.addEventListener('resize', resize);
    return () => {
      observer.disconnect();
      mq.removeEventListener('change', resize);
      window.removeEventListener('resize', resize);
    };
  });

  // Static sound mark for idle. During capture only measured levels are drawn.
  function silhouette(t: number, right: boolean) {
    const peak = (p: number, w: number) => Math.exp(-(((t - p) / w) ** 2));
    return right
      ? 0.17 * peak(0.08, 0.057) +
          0.59 * peak(0.235, 0.089) +
          0.2 * peak(0.37, 0.059) +
          0.91 * peak(0.55, 0.088) +
          0.37 * peak(0.705, 0.091) +
          0.08 * peak(0.866, 0.05)
      : 0.11 * peak(0.088, 0.064) +
          0.39 * peak(0.206, 0.062) +
          0.96 * peak(0.354, 0.099) +
          0.26 * peak(0.505, 0.058) +
          0.53 * peak(0.659, 0.098) +
          0.13 * peak(0.822, 0.064);
  }
  $effect(() => {
    const reading = live;
    const recording = reading.phase === 'recording';
    if (recording && !previous) recent.length = 0;
    previous = recording;
    if (recording) {
      recent.unshift(Math.sqrt(Math.max(0, reading.level)));
      recent.length = Math.min(recent.length, 180);
    }
    const w = width,
      h = height,
      dpr = scale;
    if (!canvas || !w || !h) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const mid = w / 2,
      y0 = h / 2;
    const gap = Math.min(64, h * 0.39);
    const columns = Math.max(2, Math.floor((mid - gap) / 4.3));
    const dx = (mid - gap - 2) / columns;
    const rows = Math.floor((y0 - 6) / 4.1);
    const gradient = ctx.createLinearGradient(0, 0, w, 0);
    gradient.addColorStop(0, theme.secondary);
    gradient.addColorStop(0.42, theme.accent);
    gradient.addColorStop(0.58, theme.accent);
    gradient.addColorStop(1, theme.secondary);
    ctx.fillStyle = gradient;
    for (const direction of [-1, 1]) {
      for (let i = 0; i <= columns; i++) {
        const x = mid + direction * (gap + i * dx);
        const t = i / columns;
        const edge = Math.min(1, t * 9 + 0.18, (1 - t) * 6 + 0.13);
        const seed = i * 17.27 + direction * 2.7;
        const shape =
          silhouette(t, direction > 0) *
          (0.9 + 0.12 * Math.sin(seed) + 0.07 * Math.sin(seed * 0.53));
        const level = reduce ? reading.level : (recent[i] ?? 0);
        const amplitude = (recording ? level : shape) * rows * edge;
        const offset = recording ? 0 : Math.sin(seed * 0.082) * amplitude * 0.095;
        const bound = Math.min(rows, Math.ceil(amplitude * 1.25) + 1);
        for (let j = -bound; j <= bound; j++) {
          const depth = Math.abs(j - offset) / (amplitude + 0.4);
          const intensity = Math.max(0.0, Math.min(1, 1.35 - depth * 1.25));
          const grain = 0.84 + 0.16 * Math.sin(seed * 1.49 + j * 19.39);
          const alpha =
            j === 0 ? 0.85 : Math.max(0, intensity * grain + 0.07 - Math.max(0, depth - 1) * 0.34);
          if (alpha <= 0) continue;
          ctx.globalAlpha = alpha * edge;
          ctx.beginPath();
          ctx.arc(x, y0 + j * 4.1, 1.23 + 0.26 * intensity, 0, Math.PI * 2);
          ctx.fill();
        }
      }
    }
    ctx.globalAlpha = 1;
  });
</script>

<canvas bind:this={canvas} aria-hidden="true"></canvas>

<style>
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
</style>
