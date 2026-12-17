<script lang="ts">
  const phases = {
    idle: {
      label: 'Играть',
      icon: 'M8 5 L13 8.5 L18 12 L13 15.5 L8 19 L8 12 L8 5',
    },
    check: {
      label: 'Проверка файлов',
      icon: 'M7 4.5 L13 4.5 L17 8.5 L17 19.5 L7 19.5 L7 12 L7 4.5',
    },
    start: {
      label: 'Запуск игры',
      icon: 'M5 12 L11 12 L18 12 L13 7 L18 12 L13 17 L13 17',
    },
    running: {
      label: 'В игре',
      icon: 'M5 12 L8 15 L10 17 L13 14 L16 11 L19 8 L19 8',
    },
  } as const;

  interface Props {
    phase: keyof typeof phases;
    progress: number;
    disabled: boolean;
    onclick: () => void;
  }

  let { phase, progress, disabled, onclick }: Props = $props();
  const phaseEntries = Object.entries(phases);
  const phaseIndex = $derived(phaseEntries.findIndex(([name]) => name === phase));
  const busy = $derived(phase === 'check' || phase === 'start');
</script>

<div class="play-slot">
  <button
    type="button"
    class="play"
    data-phase={phase}
    aria-label={phases[phase].label}
    aria-busy={busy}
    {disabled}
    {onclick}
  >
    <span class="progress" aria-hidden="true" style:transform="scaleX({progress})"></span>
    <span class="content" aria-hidden="true">
      <svg class="icon" width="19" height="19" viewBox="0 0 24 24" fill="none" aria-hidden="true">
        <path
          class="glyph"
          d={phases[phase].icon}
          style:--glyph={`path("${phases[phase].icon}")`}
        />
        <path class="file-line" d="M9.5 13h5" />
      </svg>
      <span class="labels">
        {#each phaseEntries as [name, state], index (name)}
          <span class:active={phase === name} class:past={index < phaseIndex}>
            {state.label}
          </span>
        {/each}
      </span>
    </span>
  </button>
</div>

<style>
  .play-slot {
    flex: 0 0 168px;
    height: 40px;
  }

  .play {
    position: relative;
    width: 124px;
    height: 100%;
    border-radius: 10px;
    overflow: hidden;
    background: var(--accent);
    color: var(--accent-fg);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.16);
    font-size: 14px;
    font-weight: 500;
    transition:
      width 0.4s var(--ease),
      border-radius 0.4s var(--ease),
      background-color 0.32s var(--ease),
      color 0.32s var(--ease),
      box-shadow 0.32s var(--ease),
      opacity 0.18s var(--ease),
      transform 0.18s var(--ease);
  }

  .play:hover:not(:disabled) {
    background: #eb664e;
  }

  .play:active:not(:disabled) {
    transform: scale(0.96);
  }

  .play:disabled[data-phase='idle'] {
    opacity: 0.45;
  }

  .play[data-phase='check'] {
    width: 168px;
    border-radius: 20px;
    background: #e8715b;
  }

  .play[data-phase='start'] {
    width: 148px;
    border-radius: 20px;
    background: #e86149;
  }

  .play[data-phase='running'] {
    width: 118px;
    border-radius: 12px;
    background: var(--bg-elevated);
    color: var(--status-ok);
    box-shadow: inset 0 0 0 1px rgba(76, 195, 138, 0.24);
  }

  .progress {
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, rgba(255, 245, 229, 0.18) calc(100% - 10px), transparent);
    opacity: 0;
    transform-origin: left center;
    transition:
      transform 0.55s var(--ease),
      opacity 0.24s var(--ease);
  }

  .play[aria-busy='true'] .progress {
    opacity: 1;
  }

  .content {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    gap: 7px;
    padding-inline: 19px 8px;
    transition: transform 0.4s var(--ease);
  }

  .play[data-phase='check'] .content {
    transform: translateX(-8px);
  }

  .icon {
    flex: none;
    overflow: visible;
    stroke: currentColor;
    stroke-width: 1.85;
    stroke-linejoin: round;
    stroke-linecap: round;
    transition: transform 0.26s var(--ease);
  }

  .play:hover:not(:disabled) .icon {
    transform: translateX(2px);
  }

  .glyph {
    d: var(--glyph);
    transition: d 0.36s var(--ease);
  }

  .file-line {
    opacity: 0;
    stroke-dasharray: 5;
    stroke-dashoffset: 5;
    transition:
      opacity 0.16s var(--ease),
      stroke-dashoffset 0.24s var(--ease);
  }

  .play[data-phase='check'] .file-line {
    opacity: 1;
    stroke-dashoffset: 0;
    transition-delay: 0.08s;
  }

  .labels {
    display: grid;
    align-items: center;
    white-space: nowrap;
  }

  .labels > span {
    grid-area: 1 / 1;
    opacity: 0;
    transform: translateY(9px);
    transition:
      opacity 0.14s var(--ease),
      transform 0.28s var(--ease);
  }

  .labels > .past {
    transform: translateY(-9px);
  }

  .labels > .active {
    opacity: 1;
    transform: translateY(0);
    transition-delay: 0.07s;
  }
</style>
