import { getCurrentWindow } from '@tauri-apps/api/window';

export function isTauriEnv(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function minimizeWindow(): Promise<void> {
  if (!isTauriEnv()) return;
  await getCurrentWindow().minimize();
}

export async function hideWindow(): Promise<void> {
  if (!isTauriEnv()) return;
  await getCurrentWindow().hide();
}
