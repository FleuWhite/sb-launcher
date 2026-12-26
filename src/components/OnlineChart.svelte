<script lang="ts">
  import { untrack } from 'svelte';
  import { DAY_MS, type ServerOnline } from '../lib/servers';

  interface Props {
    data: ServerOnline | undefined;
    serverLabel: string | null;
    loading: boolean;
    reducedMotion: boolean;
  }

  let { data, serverLabel, loading, reducedMotion }: Props = $props();

  const timeFormat = new Intl.DateTimeFormat('ru-RU', { hour: '2-digit', minute: '2-digit' });
  const playerFormat = new Intl.NumberFormat('ru-RU');

  let displayYs = $state<number[]>([]);
  let displayOnline = $state<number | undefined>(undefined);
  let selectedX = $state<number | null>(null);

  const points = $derived.by(() => {
    if (!data) return [];
    const start = data.time - DAY_MS;
    const samples = [...data.history, { time: data.time, online: data.online }];
    const maxOnline = Math.max(1, ...samples.map(({ online }) => online));

    return samples.map((point, index) => ({
      ...point,
      index,
      x: ((point.time - start) / DAY_MS) * 100,
      y: 92 - (point.online / maxOnline) * 84,
    }));
  });
  const axisTimes = $derived.by(() => {
    const end = data?.time;
    return end === undefined ? [] : [1, 0.75, 0.5, 0.25, 0].map((fraction) => end - fraction * DAY_MS);
  });

  $effect(() => {
    const nextYs = points.map(({ y }) => y);
    const nextOnline = data?.online;
    const animate = !reducedMotion;
    if (nextYs.length < 2) selectedX = null;

    return untrack(() => {
      const fromYs = displayYs;
      const fromOnline = displayOnline;
      if (!animate || fromOnline === undefined || nextOnline === undefined) {
        displayYs = nextYs;
        displayOnline = nextOnline;
        return;
      }

      const start = performance.now();
      const matchingLengths = fromYs.length === nextYs.length;
      let frame = requestAnimationFrame(function step(now) {
        const progress = Math.max(0, Math.min(1, (now - start) / 520));
        const eased = 1 - (1 - progress) ** 4;
        displayYs = matchingLengths
          ? nextYs.map((y, index) => fromYs[index] + (y - fromYs[index]) * eased)
          : nextYs;
        displayOnline = Math.round(fromOnline + (nextOnline - fromOnline) * eased);
        if (progress < 1) frame = requestAnimationFrame(step);
      });
      return () => cancelAnimationFrame(frame);
    });
  });

  const activeYs = $derived(displayYs.length === points.length ? displayYs : points.map(({ y }) => y));
  const spark = $derived(points.map(({ x }, index) => `${x},${activeYs[index]}`).join(' '));
  const area = $derived(`${spark} 100,100 ${points[0]?.x ?? 0},100`);
  const nowTop = $derived(activeYs.at(-1) ?? 92);
  const selectedPoint = $derived.by(() => {
    const x = selectedX;
    if (x === null) return null;
    return points.reduce<(typeof points)[number] | null>(
      (closest, point) =>
        !closest || Math.abs(point.x - x) < Math.abs(closest.x - x) ? point : closest,
      null,
    );
  });

  function selectByPointer(event: PointerEvent & { currentTarget: HTMLDivElement }) {
    const { left, width } = event.currentTarget.getBoundingClientRect();
    if (width > 0) selectedX = ((event.clientX - left) / width) * 100;
  }

  function selectByKey(event: KeyboardEvent) {
    const lastIndex = points.length - 1;
    const index = selectedPoint?.index ?? lastIndex;
    let nextIndex: number;

    switch (event.key) {
      case 'ArrowLeft':
      case 'ArrowDown':
        nextIndex = Math.max(0, index - 1);
        break;
      case 'ArrowRight':
      case 'ArrowUp':
        nextIndex = Math.min(lastIndex, index + 1);
        break;
      case 'Home':
        nextIndex = 0;
        break;
      case 'End':
        nextIndex = lastIndex;
        break;
      default:
        return;
    }

    event.preventDefault();
    selectedX = points[nextIndex].x;
  }
</script>

<div class="chart-panel">
  <div class="chart-head">
    <span class="chart-title">{serverLabel ? `Онлайн ${serverLabel}` : 'Онлайн'}</span>
    {#if data}
      {#if data.queue > 0}
        <span class="chart-queue anim-in">
          <span class="chart-queue-value">{playerFormat.format(data.queue)}</span> в очереди
        </span>
      {/if}
      <span class="chart-value">{playerFormat.format(displayOnline ?? data.online)}</span>
      <span class="chart-unit">игроков</span>
    {/if}
  </div>

  {#if data && points.length > 1}
    <div class="chart-box">
      <svg
        class="chart"
        aria-hidden="true"
        width="100%"
        height="56"
        viewBox="0 0 100 100"
        preserveAspectRatio="none"
      >
        <path
          d="M0 25 H100 M0 50 H100 M0 75 H100"
          stroke="rgba(239, 233, 222, 0.06)"
          stroke-width="1"
          vector-effect="non-scaling-stroke"
        />
        <polygon points={area} fill="rgba(239, 233, 222, 0.06)" />
        <polyline
          points={spark}
          fill="none"
          stroke="#efe9de"
          stroke-width="1.5"
          stroke-linejoin="round"
          vector-effect="non-scaling-stroke"
        />
      </svg>

      <span class="now" aria-hidden="true" style:top="{nowTop}%"></span>

      <div
        class="chart-scrubber"
        role="slider"
        tabindex="0"
        aria-label="История онлайна сервера"
        aria-valuemin={0}
        aria-valuemax={points.length - 1}
        aria-valuenow={selectedPoint?.index ?? points.length - 1}
        aria-valuetext={`${timeFormat.format(selectedPoint?.time ?? data.time)}, ${playerFormat.format(selectedPoint?.online ?? data.online)} игроков`}
        onpointerenter={selectByPointer}
        onpointermove={selectByPointer}
        onpointerleave={() => (selectedX = null)}
        onpointercancel={() => (selectedX = null)}
        onfocus={() => (selectedX ??= 100)}
        onblur={() => (selectedX = null)}
        onkeydown={selectByKey}
      ></div>

      {#if selectedPoint}
        <div class="chart-guide" aria-hidden="true" style:left="{selectedPoint.x}%">
          <span class="chart-marker" style:top="{activeYs[selectedPoint.index]}%"></span>
          <span class="chart-tooltip" class:to-left={selectedPoint.x > 50}>
            <time datetime={new Date(selectedPoint.time).toISOString()}>
              {timeFormat.format(selectedPoint.time)}
            </time>
            <span>{playerFormat.format(selectedPoint.online)}</span>
          </span>
        </div>
      {/if}
    </div>

    <div class="chart-axis" aria-hidden="true">
      {#each axisTimes as time (time)}
        <span>{timeFormat.format(time)}</span>
      {/each}
    </div>
  {:else if serverLabel}
    <span class="chart-empty">
      {loading ? 'Загружаю онлайн' : 'История онлайна недоступна'}
    </span>
  {/if}
</div>

<style>
  .chart-panel {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .chart-head {
    display: flex;
    align-items: baseline;
    gap: 8px;
    height: 28px;
  }

  .chart-title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    color: var(--text-muted);
  }

  .chart-queue {
    margin-right: 8px;
    font-size: 12px;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .chart-queue-value {
    font-family: var(--font-mono);
    font-weight: 500;
    color: var(--text-primary);
  }

  .chart-value {
    font-family: var(--font-mono);
    font-size: 24px;
    line-height: 28px;
    font-weight: 500;
  }

  .chart-unit,
  .chart-empty {
    font-size: 12px;
    color: var(--text-muted);
  }

  .chart-empty {
    display: grid;
    place-items: center;
    height: 56px;
  }

  .chart-box {
    position: relative;
    height: 56px;
  }

  .chart {
    position: absolute;
    inset: 0;
    display: block;
  }

  :global(.boot) .chart {
    animation: sb-draw 0.9s var(--ease) 0.3s both;
  }

  .now {
    position: absolute;
    right: -3px;
    width: 6px;
    height: 6px;
    margin-top: -3px;
    border-radius: 3px;
    background: var(--text-primary);
  }

  :global(.boot) .now {
    animation: sb-fade 0.24s var(--ease) 1.1s both;
  }

  .chart-scrubber {
    position: absolute;
    inset: 0;
    cursor: crosshair;
  }

  .chart-scrubber:focus-visible {
    outline: 1px solid var(--text-secondary);
    outline-offset: 3px;
    border-radius: 3px;
  }

  .chart-guide {
    position: absolute;
    inset-block: 0;
    width: 1px;
    background: rgba(239, 233, 222, 0.36);
    pointer-events: none;
  }

  .chart-marker {
    position: absolute;
    left: 0;
    width: 8px;
    height: 8px;
    border: 2px solid var(--text-primary);
    border-radius: 50%;
    background: var(--bg-elevated);
    transform: translate(-50%, -50%);
  }

  .chart-tooltip {
    position: absolute;
    top: 2px;
    left: 8px;
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 4px 8px;
    border: 1px solid var(--border-subtle);
    border-radius: 6px;
    background: var(--bg-elevated);
    box-shadow: 0 3px 12px rgba(0, 0, 0, 0.32);
    font: 500 12px/16px var(--font-mono);
    white-space: nowrap;
  }

  .chart-tooltip.to-left {
    left: auto;
    right: 8px;
  }

  .chart-tooltip time {
    color: var(--text-secondary);
    font-size: 11px;
    font-weight: 400;
  }

  .chart-axis {
    display: flex;
    justify-content: space-between;
    font-family: var(--font-mono);
    font-size: 11px;
    line-height: 12px;
    color: var(--text-muted);
  }
</style>
