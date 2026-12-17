<script lang="ts">
  import { onMount } from 'svelte';
  import ServerSelect from './ServerSelect.svelte';
  import type { AccountFormState, LaunchFlags, ServerInfo } from '../lib/types';

  interface Props {
    mode: 'new' | 'edit';
    status: 'open' | 'closing';
    servers: ServerInfo[];
    form: AccountFormState;
    error: string;
    errorCount: number;
    onClose: () => void;
    onSave: () => void;
    onPlay: () => void;
    onUpdateForm: (patch: Partial<AccountFormState>) => void;
  }

  let {
    mode,
    status,
    servers,
    form,
    error,
    errorCount,
    onClose,
    onSave,
    onPlay,
    onUpdateForm,
  }: Props = $props();

  let nickInput = $state<HTMLInputElement | null>(null);
  let showAdvanced = $state<boolean>(false);

  onMount(() => {
    showAdvanced = Boolean(form.customHost.trim() || form.extraArgs.trim());
    nickInput?.focus();
  });

  function handleBackdropClick(e: MouseEvent) {
    if (e.target === e.currentTarget) {
      onClose();
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    } else if (e.key === 'Enter' && (e.target as HTMLElement)?.tagName === 'INPUT') {
      e.preventDefault();
      if (mode === 'edit') {
        onSave();
      } else {
        onPlay();
      }
    }
  }

  function toggleFlag(key: keyof LaunchFlags) {
    onUpdateForm({
      flags: {
        ...form.flags,
        [key]: !form.flags[key],
      },
    });
  }

  const flagOptions: { key: keyof LaunchFlags; label: string }[] = [
    { key: 'autologin', label: 'Автологин (-x)' },
    { key: 'widescreen', label: 'Широкий экран' },
    { key: 'newGraphics', label: 'Новая графика' },
    { key: 'newGrass', label: 'Новая трава' },
    { key: 'preload', label: 'Предзагрузка (-ldo)' },
    { key: 'lowPc', label: 'Слабый ПК (-t)' },
  ];

  const nickWrapClass = $derived(
    error ? `nick-wrap err ${errorCount % 2 ? 'shake-a' : 'shake-b'}` : 'nick-wrap',
  );
  const title = $derived(mode === 'edit' ? 'Изменить аккаунт' : 'Новый запуск');
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="overlay"
  class:closing={status === 'closing'}
  role="presentation"
  onclick={handleBackdropClick}
  onkeydown={handleKeyDown}
>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={title}>
    <div class="dialog-head">
      <span class="dialog-title">{title}</span>
      <button type="button" class="icon-btn" aria-label="Закрыть" onclick={onClose}>
        <svg
          aria-hidden="true"
          width="16"
          height="16"
          viewBox="0 0 24 24"
          fill="none"
          stroke="#aaa398"
          stroke-width="1.5"
          stroke-linecap="round"
        >
          <path d="M7 7l10 10M17 7L7 17" />
        </svg>
      </button>
    </div>

    <div class="dialog-body">
      <label class="field">
        Ник
        <span class={nickWrapClass}>
          <input
            bind:this={nickInput}
            type="text"
            value={form.nick}
            oninput={(e) => onUpdateForm({ nick: e.currentTarget.value })}
            placeholder="Имя_Фамилия"
            autocomplete="off"
            spellcheck="false"
          />
        </span>
      </label>

      <div class="row-2">
        <div class="field">
          Сервер
          <ServerSelect
            {servers}
            value={form.server}
            disabled={form.customHost.trim().length > 0}
            onChange={(server) => onUpdateForm({ server })}
          />
        </div>

        <div class="field">
          Память
          <div class="seg mem-seg">
            <button
              type="button"
              class:active={form.memory === 2048}
              aria-pressed={form.memory === 2048}
              onclick={() => onUpdateForm({ memory: 2048 })}
            >
              2 ГБ
            </button>
            <button
              type="button"
              class:active={form.memory === 4096}
              aria-pressed={form.memory === 4096}
              onclick={() => onUpdateForm({ memory: 4096 })}
            >
              4 ГБ
            </button>
          </div>
        </div>
      </div>

      <div class="switches">
        <div class="switch-row">
          <span>Discord RPC</span>
          <button
            type="button"
            role="switch"
            aria-checked={form.discordRpc}
            aria-label="Discord RPC"
            class="sw"
            class:on={form.discordRpc}
            onclick={() => onUpdateForm({ discordRpc: !form.discordRpc })}
          >
            <i></i>
          </button>
        </div>
        <div class="switch-row">
          <span>Оконный режим</span>
          <button
            type="button"
            role="switch"
            aria-checked={form.windowed}
            aria-label="Оконный режим"
            class="sw"
            class:on={form.windowed}
            onclick={() => onUpdateForm({ windowed: !form.windowed })}
          >
            <i></i>
          </button>
        </div>
      </div>

      <button
        type="button"
        class="adv-toggle"
        aria-expanded={showAdvanced}
        onclick={() => (showAdvanced = !showAdvanced)}
      >
        <span>Флаги и аргументы</span>
        <svg
          aria-hidden="true"
          class:open={showAdvanced}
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

      {#if showAdvanced}
        <div class="adv-box anim-in">
          <div class="flag-grid">
            {#each flagOptions as opt (opt.key)}
              <button
                type="button"
                class="flag-chip"
                class:on={form.flags[opt.key]}
                aria-pressed={form.flags[opt.key]}
                onclick={() => toggleFlag(opt.key)}
              >
                {opt.label}
              </button>
            {/each}
          </div>

          <div class="row-host">
            <label class="field">
              Свой IP / хост (опционально)
              <input
                type="text"
                class="compact-input"
                value={form.customHost}
                oninput={(e) => onUpdateForm({ customHost: e.currentTarget.value })}
                placeholder="space.arizona-rp.com"
                spellcheck="false"
              />
            </label>
            <label class="field">
              Порт
              <input
                type="text"
                class="compact-input"
                value={form.customPort}
                oninput={(e) => onUpdateForm({ customPort: e.currentTarget.value })}
                placeholder="7777"
                spellcheck="false"
              />
            </label>
          </div>

          <label class="field">
            Доп. аргументы
            <input
              type="text"
              class="compact-input mono"
              value={form.extraArgs}
              oninput={(e) => onUpdateForm({ extraArgs: e.currentTarget.value })}
              placeholder="--remote-debugging-port=9222"
              spellcheck="false"
            />
          </label>
        </div>
      {/if}

      {#if error}
        <div class="error-msg anim-in">{error}</div>
      {/if}
    </div>

    <div class="actions">
      {#if mode === 'edit'}
        <button type="button" class="btn-secondary" onclick={onClose}>Отмена</button>
        <button type="button" class="btn-primary" onclick={onSave}>Сохранить</button>
      {:else}
        <button type="button" class="btn-secondary" onclick={onSave}>Сохранить</button>
        <button type="button" class="btn-primary" onclick={onPlay}>Играть</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .overlay {
    position: absolute;
    inset: 0;
    background: rgba(12, 11, 10, 0.56);
    display: grid;
    place-items: center;
    z-index: 20;
    animation: sb-fade 0.2s var(--ease) both;
  }

  .overlay.closing {
    animation: sb-out 0.18s var(--ease) both;
  }

  .dialog {
    width: 368px;
    max-height: 444px;
    box-sizing: border-box;
    padding: 20px;
    border-radius: 16px;
    background: var(--bg-card);
    border: 1px solid rgba(239, 233, 222, 0.1);
    box-shadow: 0 16px 48px rgba(0, 0, 0, 0.4);
    display: flex;
    flex-direction: column;
    gap: 12px;
    animation: sb-dlg 0.32s var(--ease) both;
  }

  .overlay.closing .dialog {
    animation: sb-dlg-out 0.18s var(--ease) both;
  }

  .dialog-head {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
  }

  .dialog-title {
    flex: 1;
    font-size: 16px;
    font-weight: 500;
  }

  .dialog-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding-right: 2px;
  }

  .dialog-body::-webkit-scrollbar {
    width: 4px;
  }

  .dialog-body::-webkit-scrollbar-thumb {
    background: rgba(239, 233, 222, 0.14);
    border-radius: 2px;
  }

  .icon-btn {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    display: grid;
    place-items: center;
  }

  .icon-btn:hover {
    background: rgba(239, 233, 222, 0.06);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .nick-wrap {
    display: block;
  }

  .nick-wrap.err input {
    border-color: rgba(229, 72, 77, 0.6);
  }

  .nick-wrap.shake-a {
    animation: sb-shake 0.32s var(--ease);
  }

  .nick-wrap.shake-b {
    animation: sb-shake2 0.32s var(--ease);
  }

  input {
    font: inherit;
    font-size: 14px;
    color: var(--text-primary);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    height: 40px;
    padding: 0 12px;
    outline: none;
    box-sizing: border-box;
    width: 100%;
    user-select: text;
    transition: border-color 0.15s var(--ease);
  }

  input:focus {
    border-color: rgba(239, 233, 222, 0.32);
  }

  .compact-input {
    height: 32px;
    font-size: 12px;
    padding: 0 10px;
  }

  .compact-input.mono {
    font-family: var(--font-mono);
  }

  .row-2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .row-host {
    display: grid;
    grid-template-columns: 1fr 76px;
    gap: 8px;
  }

  .mem-seg {
    height: 40px;
  }

  .mem-seg button {
    flex: 1;
    height: 32px;
    font-size: 14px;
    color: var(--text-muted);
    background: transparent;
  }

  .mem-seg button.active {
    background: var(--bg-elevated);
    color: var(--text-primary);
  }

  .switches {
    display: flex;
    flex-direction: column;
  }

  .switch-row {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 36px;
    font-size: 13px;
    color: var(--text-secondary);
  }

  .switch-row span {
    flex: 1;
  }

  .adv-toggle {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 28px;
    padding: 0 4px;
    font-size: 12px;
    color: var(--text-muted);
    border-radius: 6px;
  }

  .adv-toggle:hover {
    color: var(--text-secondary);
    background: rgba(239, 233, 222, 0.04);
  }

  .adv-toggle svg {
    transition: transform 0.2s var(--ease);
  }

  .adv-toggle svg.open {
    transform: rotate(180deg);
  }

  .adv-box {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-top: 2px;
  }

  .flag-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
  }

  .flag-chip {
    height: 28px;
    padding: 0 8px;
    border-radius: 6px;
    font-size: 12px;
    color: var(--text-muted);
    background: rgba(239, 233, 222, 0.03);
    box-shadow: inset 0 0 0 1px rgba(239, 233, 222, 0.08);
    text-align: center;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .flag-chip.on {
    color: var(--text-primary);
    background: var(--bg-elevated);
    box-shadow: inset 0 0 0 1px rgba(239, 233, 222, 0.2);
  }

  .error-msg {
    font-size: 12px;
    color: var(--status-err);
  }

  .actions {
    display: flex;
    gap: 8px;
    margin-top: 4px;
    flex: none;
  }

  .btn-secondary,
  .btn-primary {
    flex: 1;
    height: 40px;
    border-radius: 8px;
    text-align: center;
    font-size: 14px;
    font-weight: 500;
  }

  .btn-secondary {
    background: var(--bg-elevated);
    box-shadow: inset 0 0 0 1px var(--border-subtle);
    color: var(--text-primary);
  }

  .btn-secondary:hover {
    background: #302d29;
  }

  .btn-primary {
    background: var(--accent);
    color: var(--accent-fg);
  }

  .btn-primary:hover {
    background: #eb664e;
  }

  .btn-primary:active,
  .btn-secondary:active {
    transform: scale(0.98);
  }
</style>
