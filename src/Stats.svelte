<script lang="ts">
  import { tr, ui } from './locale.svelte';

  import { onMount } from 'svelte';
  import type { Entry } from './data';
  import Picker from './Picker.svelte';
  let { entries, enabled }: { entries: Entry[]; enabled: boolean } = $props();
  let days = $state(7),
    today = $state(new Date());
  let speed = $state(Number(localStorage.getItem('sona.typingSpeed')) || 40);
  const dateLabel = $derived(
    new Intl.DateTimeFormat(ui.language, { day: 'numeric', month: 'short' }),
  );
  const weekday = $derived(new Intl.DateTimeFormat(ui.language, { weekday: 'short' }));
  const num = $derived(new Intl.NumberFormat(ui.language));
  const dateKey = (date: Date) => date.toDateString();
  function clock(seconds: number) {
    const total = Math.round(seconds);
    if (total >= 3600)
      return Math.floor(total / 3600) + tr(' ч ') + Math.floor((total % 3600) / 60) + tr(' мин');
    if (total >= 60) return Math.floor(total / 60) + tr(' мин ') + (total % 60) + tr(' с');
    return total + tr(' с');
  }
  onMount(() => {
    const timer = setInterval(() => {
      const now = new Date();
      if (dateKey(now) !== dateKey(today)) today = now;
    }, 30000);
    return () => clearInterval(timer);
  });
  const data = $derived.by(() => {
    const buckets = Array.from({ length: days }, (_, index) => {
      const date = new Date(today);
      date.setDate(date.getDate() - days + 1 + index);
      return { date, words: 0, seconds: 0, count: 0 };
    });
    const map = new Map(buckets.map((b) => [dateKey(b.date), b]));
    for (const e of entries) {
      const bucket = map.get(dateKey(new Date(e.time * 1000)));
      if (!bucket) continue;
      bucket.words += e.text.match(/[\p{L}\p{N}]+(?:[-’'][\p{L}\p{N}]+)*/gu)?.length ?? 0;
      bucket.seconds += e.duration;
      bucket.count++;
    }
    return buckets;
  });
  const total = $derived(
    data.reduce(
      (sum, b) => ({
        count: sum.count + b.count,
        words: sum.words + b.words,
        seconds: sum.seconds + b.seconds,
      }),
      { words: 0, count: 0, seconds: 0 },
    ),
  );
  const max = $derived(Math.max(1, ...data.map((b) => b.words)));
  const saved = $derived(Math.max(0, (60 * total.words) / speed - total.seconds));
</script>

<div class="range">
  <strong>{dateLabel.format(data[0].date)} – {dateLabel.format(today)}</strong>
  <div>
    {#each [7, 30] as n}<button aria-pressed={days === n} onclick={() => (days = n)}
        >{n} {tr('дней')}</button
      >{/each}
  </div>
</div>
<dl>
  <div>
    <dt>{tr('Слов')}</dt>
    <dd>{num.format(total.words)}</dd>
  </div>
  <div>
    <dt>{tr('Записей')}</dt>
    <dd>{total.count}</dd>
  </div>
  <div>
    <dt>{tr('Длительность')}</dt>
    <dd>{clock(total.seconds)}</dd>
  </div>
  <div>
    <dt>{tr('Экономия времени')}</dt>
    <dd>{saved > 0 ? '≈ ' : ''}{clock(saved)}</dd>
  </div>
</dl>
<h2>{tr('Слов по дням')}</h2>
{#if total.count}
  <div class={['chart', { month: days === 30 }]}>
    {#each data as point, i}
      <div
        class="day-column"
        title={dateLabel.format(point.date) + ' · ' + num.format(point.words)}
        aria-label={dateLabel.format(point.date) + tr(', слов ') + point.words}
        role="img"
      >
        <div
          class={['bar', { 'empty-bar': !point.words }]}
          style:height={point.words ? Math.max(3, (point.words / max) * 100) + '%' : '2px'}
        >
          <span>{num.format(point.words)}</span>
        </div>
        <small
          >{days === 7
            ? weekday.format(point.date)
            : i % 5 === 0 || i === days - 1
              ? point.date.getDate()
              : ''}</small
        >
      </div>
    {/each}
  </div>
{:else}
  <div class="empty">
    <strong>{tr('За этот период записей нет')}</strong>
    <p>
      {enabled
        ? tr('Здесь появятся данные после первой сохранённой диктовки.')
        : tr('Включи историю в настройках, чтобы учитывать новые диктовки.')}
    </p>
  </div>
{/if}
<div class="option">
  <strong>{tr('Скорость печати')}</strong>
  <Picker
    label={tr('Скорость печати')}
    value={String(speed)}
    options={[20, 30, 40, 50, 60, 70, 80, 90, 100].map((s) => ({
      value: String(s),
      name: s + tr(' слов/мин'),
    }))}
    choose={async (s) => {
      speed = Number(s);
      localStorage.setItem('sona.typingSpeed', s);
    }}
  />
</div>
<p class="note">
  {tr(
    'Учитываются тексты из истории, включая файлы. Из времени набора вычитается длительность записей. Редактирование и проверка текста в оценку не входят.',
  )}
</p>

<style>
  .range,
  .range div,
  dl,
  .chart {
    display: flex;
    align-items: center;
  }
  .range {
    justify-content: space-between;
  }
  .range div {
    padding: 3px;
    border-radius: 9px;
    background: var(--panel);
  }
  .range button {
    padding: 6px 12px;
    color: var(--muted);
    font-size: 13px;
    border-radius: 6px;
  }
  .range button:hover {
    color: white;
  }
  .range button[aria-pressed='true'] {
    color: white;
    background: var(--edge);
  }
  dl {
    margin: 24px 0 34px;
    border-block: 1px solid var(--line);
    padding: 23px 0;
    gap: 12px;
    justify-content: space-between;
  }
  dt {
    font-size: 13px;
    color: var(--muted);
  }
  dd {
    font-size: clamp(18px, 2.1vw, 26px);
    font-weight: 570;
    letter-spacing: -0.04em;
    margin-top: 6px;
  }
  dl div:last-child dd {
    color: var(--accent-text);
  }
  .chart {
    height: clamp(100px, 21vh, 214px);
    align-items: end;
    gap: 12px;
    margin: 48px 0 54px;
    border-bottom: 1px solid var(--line);
    background: repeating-linear-gradient(
      to top,
      transparent 0 calc(33.33% - 1px),
      var(--line) calc(33.33% - 1px) 33.33%
    );
  }
  .chart.month {
    gap: 4px;
  }
  .day-column {
    height: 100%;
    flex: 1;
    display: flex;
    align-items: end;
    justify-content: center;
    position: relative;
  }
  .bar {
    position: relative;
    background: var(--accent);
    width: 68%;
    border-radius: 5px 5px 0 0;
    transition: height 0.25s ease;
  }
  .empty-bar {
    background: var(--edge);
  }
  .bar span,
  .day-column small {
    font-size: 12px;
    white-space: nowrap;
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    font-variant-numeric: tabular-nums;
  }
  .bar span {
    top: -23px;
  }
  .month .bar {
    width: 90%;
  }
  .month .bar span {
    display: none;
  }
  .month .day-column:hover .bar span {
    display: block;
  }
  .day-column small {
    bottom: -26px;
  }
  .note {
    margin-top: 13px;
  }
</style>
