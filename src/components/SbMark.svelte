<script lang="ts">
  const COLS = 11;
  const ROWS = 7;

  const LIT_SET = new Set([
    '1,0', '2,0', '3,0', '4,0', '6,0', '7,0', '8,0', '9,0',
    '0,1', '6,1', '10,1',
    '0,2', '6,2', '10,2',
    '1,3', '2,3', '3,3', '6,3', '7,3', '8,3', '9,3',
    '4,4', '6,4', '10,4',
    '4,5', '6,5', '10,5',
    '0,6', '1,6', '2,6', '3,6', '6,6', '7,6', '8,6', '9,6',
  ]);

  interface Dot {
    x: number;
    y: number;
    delay: number;
  }

  const offDots: Dot[] = [];
  const onDots: Dot[] = [];

  for (let r = 0; r < ROWS; r += 1) {
    for (let c = 0; c < COLS; c += 1) {
      const dot: Dot = { x: c * 3, y: r * 3, delay: 120 + c * 28 };
      if (LIT_SET.has(`${c},${r}`)) {
        onDots.push(dot);
      } else {
        offDots.push(dot);
      }
    }
  }
</script>

<svg
  role="img"
  aria-label="SB Launcher"
  data-tauri-drag-region
  width="32"
  height="20"
  viewBox="0 0 32 20"
  class="sb-mark"
>
  <g fill="rgba(239, 233, 222, 0.08)">
    {#each offDots as dot (dot.x + ',' + dot.y)}
      <rect x={dot.x} y={dot.y} width="2" height="2" />
    {/each}
  </g>
  <g fill="#efe9de">
    {#each onDots as dot (dot.x + ',' + dot.y)}
      <rect class="led" x={dot.x} y={dot.y} width="2" height="2" style:animation-delay="{dot.delay}ms" />
    {/each}
  </g>
</svg>

<style>
  .sb-mark {
    flex: none;
  }

  :global(.boot) .led {
    animation: sb-fade 0.16s var(--ease) both;
  }
</style>
