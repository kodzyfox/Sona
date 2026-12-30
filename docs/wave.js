// A simulated sound trace. No audio devices or microphone permissions.
export function wave(reduced, labels) {
  const canvas = document.querySelector('canvas'),
    ctx = canvas.getContext('2d');
  const signal = canvas.parentElement,
    stop = document.querySelector('#stop'),
    reset = document.querySelector('#reset'),
    clock = document.querySelector('#clock');
  const bars = Array.from({ length: 23 }, (_, i) => {
    const bar = document.createElement('i');
    bar.style.background = 'hsl(' + ((378 - i * 4.8) % 360) + ' 95% ' + (68 + i * 0.75) + '%)';
    document.querySelector('#levels').append(bar);
    return bar;
  });
  let w,
    h,
    ratio,
    frame,
    visible = true,
    playing = !reduced.matches,
    elapsed = 8,
    last = 0;
  const { sin, cos, exp, PI } = Math;
  // Each half is a folded ribbon viewed edge-on. Compress the envelope behind the panel.
  function draw() {
    ctx.clearRect(0, 0, w, h);
    const t = (elapsed - 8) * 0.62;
    for (const side of [-1, 1]) {
      ctx.save();
      ctx.translate(w / 2, h / 2);
      ctx.scale(side, side === 1 ? -1 : 1);
      const length = w / 2,
        step = Math.max(2, length / 220);
      const colors =
        side === -1
          ? ['#ff4a96', '#ff6661', '#ff8746', '#ff4931']
          : ['#fc589f', '#df68ee', '#9267ff', '#7265fc'];
      const ink = ctx.createLinearGradient(0, 0, length, 0);
      colors.forEach((color, i) => ink.addColorStop(i / 3, color));
      const max = h * 0.4;
      const phase = t + side * 0.43;
      const envelope = [];
      for (let x = 0; x <= length + step; x += step) {
        const u = x / length;
        const v = u + (w < 640 ? -0.19 * sin(PI * u) : 0);
        const swell = exp(-(((v - 0.59 - 0.035 * sin(phase)) / 0.24) ** 2));
        const edge = exp(-(((v - 0.97) / 0.19) ** 2));
        const size = 0.07 + 0.85 * swell + 0.36 * edge;
        const a = v * 10.4 - 4.9 + 0.38 * sin(phase * 0.94) + side * 0.23;
        const mid =
          max *
          (size * (0.6 * sin(a) + 0.11 * sin(2 * a + phase * 0.7)) + 0.04 * sin(v * 15 - phase));
        const spread = max * size * (0.44 + 0.08 * sin(phase + v * 5));
        envelope.push({
          x,
          mid,
          spread,
          b: v * 9 + 0.36 * cos(phase) + side * 0.45,
          c: v * 5 + phase * 0.55,
        });
      }
      const lineY = (p, k) => {
        const y =
          p.mid + p.spread * (k * sin(p.b + k * 0.85) + 0.68 * sin(p.c + k * 2.7) + 0.4 * k);
        return y / Math.pow(1 + Math.pow(y / (h * 0.44), 8), 1 / 8);
      };
      ctx.strokeStyle = ink;
      ctx.globalCompositeOperation = 'lighter';
      for (let layer = 0; layer < 2; layer++) {
        const count = layer ? 68 : 13;
        for (let j = 0; j < count; j++) {
          const k = (2 * j) / (count - 1) - 1;
          ctx.globalAlpha = layer ? 0.26 + 0.46 * (1 - k * k) : 0.034;
          ctx.lineWidth = layer ? 0.72 : Math.max(14, h * 0.056);
          ctx.beginPath();
          for (const p of envelope) ctx.lineTo(p.x, lineY(p, k));
          ctx.stroke();
        }
      }
      ctx.fillStyle = ink;
      for (let i = 0; i < 620; i++) {
        const p = envelope[(i * 71) % envelope.length];
        const k = sin(i * 715.71);
        const y = lineY(p, k) + max * 0.48 * sin(i * 25.711 + t * 0.3) * cos(i * 112);
        const r = 0.55 + 0.65 * (1 + sin(i * 13.325));
        ctx.globalAlpha = 0.13 + 0.33 * (1 + sin(t + i * 344.82));
        ctx.fillRect(p.x, y, r, r);
      }
      ctx.restore();
    }
    bars.forEach((bar, i) => {
      const a = elapsed * 5 - i * 0.45;
      const amp =
        0.16 +
        Math.pow(0.5 + 0.5 * cos(i * 0.62 - 0.9), 1.4) * (0.47 + 0.31 * sin(a)) +
        0.1 * cos(a * 1.7);
      bar.style.transform = 'scaleY(' + Math.max(0.13, amp) + ')';
    });
    const s = Math.floor(elapsed) % 600;
    clock.textContent =
      String(Math.floor(s / 60)).padStart(2, '0') + ':' + String(s % 60).padStart(2, '0');
  }
  function resize() {
    ratio = Math.min(2, window.devicePixelRatio || 1);
    w = canvas.clientWidth;
    h = canvas.clientHeight;
    canvas.width = Math.round(w * ratio);
    canvas.height = Math.round(h * ratio);
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    draw();
  }
  function animate(now) {
    if (now - last > 32) {
      if (last) elapsed += Math.min(0.08, (now - last) / 1000);
      last = now;
      draw();
    }
    frame = requestAnimationFrame(animate);
  }
  function update() {
    cancelAnimationFrame(frame);
    last = 0;
    signal.classList.toggle('paused', !playing);
    reset.ariaLabel = reset.title = labels().reset;
    stop.ariaLabel = stop.title = playing ? labels().stop : labels().resume;
    if (playing && visible && !document.hidden) frame = requestAnimationFrame(animate);
  }
  stop.onclick = () => {
    playing = !playing;
    update();
  };
  reset.onclick = () => {
    elapsed = 0;
    playing = false;
    draw();
    update();
  };
  reduced.addEventListener('change', () => {
    playing = !reduced.matches;
    update();
  });
  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting;
    update();
  }).observe(signal);
  new ResizeObserver(resize).observe(canvas);
  document.addEventListener('visibilitychange', update);
  resize();
  update();
  return update;
}
