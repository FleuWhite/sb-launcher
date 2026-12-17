<script lang="ts">
  import { tick } from 'svelte';
  import type { ServerInfo } from '../lib/types';

  interface Props {
    servers: ServerInfo[];
    value: number;
    disabled?: boolean;
    onChange: (serverNumber: number) => void;
  }

  let { servers, value, disabled = false, onChange }: Props = $props();

  let open = $state(false);
  let query = $state('');
  let rootEl = $state<HTMLDivElement | null>(null);
  let triggerEl = $state<HTMLButtonElement | null>(null);
  let menuEl = $state<HTMLDivElement | null>(null);
  let searchEl = $state<HTMLInputElement | null>(null);
  let listEl = $state<HTMLDivElement | null>(null);
  let menuStyle = $state('');

  const selected = $derived(servers.find((s) => s.number === value) ?? servers[0]);

  const filtered = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return servers;
    return servers.filter(
      (s) => String(s.number).includes(q) || s.name.toLowerCase().includes(q),
    );
  });

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  function scrollActiveIntoList() {
    if (!listEl) return;
    const activeItem = listEl.querySelector<HTMLButtonElement>('[aria-selected="true"]');
    if (!activeItem) return;
    const itemTop = activeItem.offsetTop;
    const itemBottom = itemTop + activeItem.offsetHeight;
    const viewTop = listEl.scrollTop;
    const viewBottom = viewTop + listEl.clientHeight;
    if (itemTop < viewTop) {
      listEl.scrollTop = itemTop;
    } else if (itemBottom > viewBottom) {
      listEl.scrollTop = itemBottom - listEl.clientHeight;
    }
  }

  async function toggleOpen() {
    if (disabled) return;
    if (open) {
      open = false;
      return;
    }
    if (triggerEl) {
      const rect = triggerEl.getBoundingClientRect();
      const width = Math.max(rect.width, 204);
      const maxLeft = Math.max(12, window.innerWidth - width - 12);
      const left = Math.min(rect.left, maxLeft);
      const top = rect.bottom + 6;
      const availableHeight = Math.max(112, window.innerHeight - top - 12);
      const listMax = Math.max(72, Math.min(184, availableHeight - 50));
      menuStyle = `left:${left}px;top:${top}px;width:${width}px;--list-max:${listMax}px`;
    }
    query = '';
    open = true;
    await tick();
    scrollActiveIntoList();
    searchEl?.focus({ preventScroll: true });
  }

  function pick(serverNumber: number) {
    onChange(serverNumber);
    open = false;
    query = '';
  }

  function handleWindowClick(e: MouseEvent) {
    if (!open) return;
    const target = e.target as Node;
    if (rootEl?.contains(target) || menuEl?.contains(target)) {
      return;
    }
    open = false;
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      open = false;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      if (filtered.length > 0) {
        pick(filtered[0].number);
      }
    }
  }
</script>

<svelte:window onclick={handleWindowClick} />

<div bind:this={rootEl} class="srv-select" onkeydown={handleKeyDown} role="presentation">
  <button
    bind:this={triggerEl}
    type="button"
    class="trigger"
    class:open
    {disabled}
    aria-haspopup="listbox"
    aria-expanded={open}
    onclick={toggleOpen}
  >
    {#if selected}
      <span class="plate">{selected.number}</span>
      <span class="trigger-name">{selected.name}</span>
    {/if}
    <svg
      class="chev"
      class:open
      aria-hidden="true"
      width="14"
      height="14"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      <path d="M6 9l6 6 6-6" />
    </svg>
  </button>

  {#if open}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      bind:this={menuEl}
      use:portal
      class="menu anim-in"
      style={menuStyle}
      role="listbox"
      tabindex="-1"
      aria-label="Выбор сервера"
      onkeydown={handleKeyDown}
    >
      <div class="search-wrap">
        <input
          bind:this={searchEl}
          type="text"
          class="search"
          bind:value={query}
          placeholder="Номер или имя..."
          autocomplete="off"
          spellcheck="false"
        />
      </div>

      <div bind:this={listEl} class="list">
        {#each filtered as s (s.number)}
          {@const active = s.number === value}
          <button
            type="button"
            role="option"
            aria-selected={active}
            class="opt"
            class:active
            onclick={() => pick(s.number)}
          >
            <span class="plate">{s.number}</span>
            <span class="opt-name">{s.name}</span>
            {#if active}
              <svg
                aria-hidden="true"
                class="check"
                width="14"
                height="14"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.5"
                stroke-linecap="round"
                stroke-linejoin="round"
              >
                <path d="M6 12.5l4 4 8-9" />
              </svg>
            {/if}
          </button>
        {:else}
          <div class="empty">Ничего не найдено</div>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .srv-select {
    position: relative;
  }

  .trigger {
    width: 100%;
    height: 40px;
    padding: 0 10px;
    border-radius: 8px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    color: var(--text-primary);
    font-size: 14px;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .trigger:hover:not(:disabled) {
    border-color: rgba(239, 233, 222, 0.16);
  }

  .trigger.open {
    border-color: rgba(239, 233, 222, 0.32);
  }

  .trigger:disabled {
    opacity: 0.45;
  }

  .trigger-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chev {
    color: var(--text-muted);
    flex: none;
    transition: transform 0.2s var(--ease);
  }

  .chev.open {
    transform: rotate(180deg);
  }

  .menu {
    position: fixed;
    background: var(--bg-card);
    border: 1px solid rgba(239, 233, 222, 0.14);
    border-radius: 10px;
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.55);
    padding: 6px;
    z-index: 40;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .search-wrap {
    flex: none;
  }

  .search {
    width: 100%;
    height: 30px;
    padding: 0 8px;
    border-radius: 6px;
    font: inherit;
    font-size: 12px;
    color: var(--text-primary);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    outline: none;
    user-select: text;
    transition: border-color 0.15s var(--ease);
  }

  .search:focus {
    border-color: rgba(239, 233, 222, 0.28);
  }

  .list {
    position: relative;
    max-height: var(--list-max, 176px);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-right: 2px;
  }

  .list::-webkit-scrollbar {
    width: 4px;
  }

  .list::-webkit-scrollbar-track {
    background: transparent;
  }

  .list::-webkit-scrollbar-thumb {
    background: rgba(239, 233, 222, 0.16);
    border-radius: 2px;
  }

  .list::-webkit-scrollbar-thumb:hover {
    background: rgba(239, 233, 222, 0.28);
  }

  .opt {
    width: 100%;
    height: 32px;
    padding: 0 8px;
    border-radius: 6px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--text-secondary);
    flex: none;
  }

  .opt:hover {
    background: rgba(239, 233, 222, 0.06);
    color: var(--text-primary);
  }

  .opt.active {
    background: var(--bg-elevated);
    color: var(--text-primary);
  }

  .opt-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .check {
    color: var(--text-primary);
    flex: none;
  }

  .empty {
    padding: 12px 8px;
    text-align: center;
    font-size: 12px;
    color: var(--text-muted);
  }
</style>
