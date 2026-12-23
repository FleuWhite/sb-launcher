<script lang="ts">
  import { onMount } from 'svelte';
  import launcherConfig from '../../src-tauri/tauri.conf.json';
  import {
    checkForLauncherUpdate,
    installPendingLauncherUpdate,
    launcherUpdate,
  } from '../lib/launcherUpdate.svelte';

  interface Props {
    gameDir: string | null;
    closeOnLaunch: boolean;
    transparentWindow: boolean;
    ready: boolean;
    desktop: boolean;
    onChooseFolder: () => Promise<string | null>;
    onCloseOnLaunch: (enabled: boolean) => Promise<void>;
    onWindowTransparency: (enabled: boolean) => Promise<void>;
    onImportBat: () => Promise<boolean>;
    onClose: () => void;
  }

  let {
    gameDir,
    closeOnLaunch,
    transparentWindow,
    ready,
    desktop,
    onChooseFolder,
    onCloseOnLaunch,
    onWindowTransparency,
    onImportBat,
    onClose,
  }: Props = $props();

  let dialog = $state<HTMLDialogElement>();
  let pending = $state(false);
  let error = $state('');

  onMount(() => dialog?.showModal());

  async function update(action: () => Promise<unknown>) {
    if (pending) return;
    pending = true;
    error = '';
    try {
      await action();
    } catch (failure) {
      error = typeof failure === 'string' ? failure : 'Не удалось сохранить настройки';
    } finally {
      pending = false;
    }
  }

  async function importAccounts() {
    if (await onImportBat()) dialog?.close();
  }

  const updateBusy = $derived(launcherUpdate.phase === 'checking' || launcherUpdate.phase === 'installing');

  const versionText = $derived.by(() => {
    const current = `Версия ${launcherConfig.version}`;
    if (launcherUpdate.phase === 'latest') return `${current} · последняя`;
    if (launcherUpdate.phase === 'available' || launcherUpdate.phase === 'installing') {
      return `${current} · есть ${launcherUpdate.version}`;
    }
    return current;
  });

  const updateButtonText = $derived.by(() => {
    switch (launcherUpdate.phase) {
      case 'checking':
        return 'Проверяю';
      case 'available':
        return `Установить ${launcherUpdate.version}`;
      case 'installing':
        if (launcherUpdate.percent === null) return 'Скачиваю';
        return launcherUpdate.percent >= 100 ? 'Устанавливаю' : `Скачиваю ${launcherUpdate.percent}%`;
      default:
        return 'Проверить обновления';
    }
  });

  function handleLauncherUpdate() {
    if (launcherUpdate.phase === 'available') void installPendingLauncherUpdate();
    else void checkForLauncherUpdate();
  }
</script>

<dialog bind:this={dialog} class="settings" closedby="any" aria-labelledby="settings-title" onclose={onClose}>
  <h2 id="settings-title">Настройки лаунчера</h2>

  <div class="setting-row">
    <div class="folder">
      <span>Папка игры</span>
      <span class="path" title={gameDir ?? undefined}>{gameDir ?? 'Не выбрана'}</span>
    </div>
    <button type="button" class="secondary" disabled={pending || !desktop} onclick={() => void update(onChooseFolder)}>
      Выбрать
    </button>
  </div>

  <div class="setting-row">
    <span id="window-transparency">Прозрачность окна</span>
    <button
      type="button"
      class="sw"
      class:on={transparentWindow}
      role="switch"
      aria-labelledby="window-transparency"
      aria-checked={transparentWindow}
      disabled={pending || !ready}
      onclick={() => void update(() => onWindowTransparency(!transparentWindow))}
    ><i></i></button>
  </div>

  <div class="setting-row">
    <span id="hide-on-launch">Скрывать в трей после запуска игры</span>
    <button
      type="button"
      class="sw"
      class:on={closeOnLaunch}
      role="switch"
      aria-labelledby="hide-on-launch"
      aria-checked={closeOnLaunch}
      disabled={pending || !ready}
      onclick={() => void update(() => onCloseOnLaunch(!closeOnLaunch))}
    ><i></i></button>
  </div>

  <div class="setting-row">
    <span id="bat-import">Аккаунты из .bat</span>
    <button
      type="button"
      class="secondary"
      aria-describedby="bat-import"
      disabled={pending || !desktop}
      onclick={() => void update(importAccounts)}
    >Импортировать</button>
  </div>

  {#if error || launcherUpdate.error}
    <p class="error" role="alert">{error || launcherUpdate.error}</p>
  {/if}

  <footer>
    <span class="version">{versionText}</span>
    <button
      type="button"
      class="secondary"
      disabled={updateBusy || !desktop}
      aria-busy={updateBusy}
      onclick={handleLauncherUpdate}
    >{updateButtonText}</button>
  </footer>
</dialog>

<style>
  .settings {
    width: min(416px, calc(100% - 32px));
    max-height: calc(100% - 32px);
    padding: 18px;
    border: 1px solid rgba(239, 233, 222, 0.14);
    border-radius: 14px;
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: 0 18px 48px rgba(0, 0, 0, 0.46);
    animation: sb-dlg 0.28s var(--ease) both;
  }

  .settings::backdrop {
    background: rgba(14, 13, 12, 0.58);
    animation: sb-fade 0.2s var(--ease) both;
  }

  h2 {
    margin: 0 0 12px;
    font-size: 18px;
    font-weight: 500;
  }

  .setting-row,
  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding-block: 12px;
    border-top: 1px solid var(--border-subtle);
    font-size: 13px;
  }

  .folder {
    display: grid;
    gap: 4px;
    min-width: 0;
  }

  .path,
  .version {
    color: var(--text-secondary);
    font: 400 11px/16px var(--font-mono);
  }

  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  footer {
    padding-bottom: 0;
  }

  .secondary {
    flex: none;
    padding: 6px 12px;
    border: 1px solid rgba(239, 233, 222, 0.16);
    border-radius: 8px;
    background: rgba(239, 233, 222, 0.06);
  }

  .secondary:hover:not(:disabled) {
    background: rgba(239, 233, 222, 0.12);
  }

  button:disabled {
    opacity: 0.48;
  }

  .error {
    margin: 0 0 10px;
    color: var(--status-err);
    font-size: 12px;
  }
</style>
