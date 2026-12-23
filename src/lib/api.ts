import { Channel, invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow, type DragDropEvent } from '@tauri-apps/api/window';
import { isTauriEnv } from './window';
import type {
  Account,
  BootstrapState,
  GameFilesReport,
  GameUpdateProgress,
  ImportBatReport,
  LaunchRequest,
  LaunchResult,
  ProcessEventPayload,
  SaveAccountResponse,
} from './types';

function stripTemp(account: Account): Omit<Account, 'temp'> {
  const { temp: _temp, ...persisted } = account;
  return persisted;
}

export async function getBootstrapState(): Promise<BootstrapState | null> {
  if (!isTauriEnv()) return null;
  return invoke<BootstrapState>('get_bootstrap_state');
}

export async function pickGameDir(): Promise<string | null> {
  if (!isTauriEnv()) return null;
  return invoke<string | null>('pick_game_dir');
}

export async function setCloseOnLaunch(enabled: boolean): Promise<void> {
  await invoke('set_close_on_launch', { enabled });
}

export async function setWindowTransparency(enabled: boolean): Promise<void> {
  await invoke('set_window_transparency', { enabled });
}

export async function saveAccount(account: Account): Promise<SaveAccountResponse> {
  return invoke<SaveAccountResponse>('save_account', { account: stripTemp(account) });
}

export async function deleteAccount(id: string): Promise<Account[]> {
  return invoke<Account[]>('delete_account', { id });
}

export async function reorderAccounts(orderedIds: string[]): Promise<Account[]> {
  return invoke<Account[]>('reorder_accounts', { orderedIds });
}

export async function setAccountRpc(id: string, enabled: boolean): Promise<Account[]> {
  return invoke<Account[]>('set_account_rpc', { id, enabled });
}

export async function importBatFiles(): Promise<ImportBatReport | null> {
  if (!isTauriEnv()) return null;
  return invoke<ImportBatReport | null>('import_bat_files');
}

export async function importBatPaths(paths: string[]): Promise<ImportBatReport> {
  return invoke<ImportBatReport>('import_bat_paths', { paths });
}

export async function listenDragDrop(
  handler: (event: DragDropEvent) => void,
): Promise<UnlistenFn> {
  if (!isTauriEnv()) {
    return () => {};
  }
  return getCurrentWindow().onDragDropEvent((event) => {
    handler(event.payload);
  });
}

export async function launchAccount(request: LaunchRequest): Promise<LaunchResult> {
  return invoke<LaunchResult>('launch_account', { request });
}

export async function listenProcessEvents(
  handler: (payload: ProcessEventPayload) => void,
): Promise<UnlistenFn> {
  if (!isTauriEnv()) {
    return () => {};
  }
  return listen<ProcessEventPayload>('account-process-changed', (event) => {
    handler(event.payload);
  });
}

export async function checkGameFiles(): Promise<GameFilesReport> {
  return invoke<GameFilesReport>('check_game_files');
}

export async function updateGameFiles(): Promise<GameFilesReport> {
  return invoke<GameFilesReport>('update_game_files');
}

/** Resolves to the newer launcher version, or null when the launcher is up to date. */
export async function checkLauncherUpdate(): Promise<string | null> {
  return invoke<string | null>('check_launcher_update');
}

/** On success the app exits to run the installer, so the promise settles only on failure. */
export async function installLauncherUpdate(onPercent: (percent: number) => void): Promise<void> {
  const onProgress = new Channel<number>();
  onProgress.onmessage = onPercent;
  await invoke('install_launcher_update', { onProgress });
}

export async function listenGameUpdateProgress(
  handler: (payload: GameUpdateProgress) => void,
): Promise<UnlistenFn> {
  if (!isTauriEnv()) {
    return () => {};
  }
  return listen<GameUpdateProgress>('game-update-progress', (event) => {
    handler(event.payload);
  });
}
