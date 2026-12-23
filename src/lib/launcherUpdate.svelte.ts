import { checkLauncherUpdate, installLauncherUpdate } from './api';

export type LauncherUpdatePhase = 'idle' | 'checking' | 'latest' | 'available' | 'installing';

/** Lives outside the settings dialog so a running check survives closing and reopening it. */
export const launcherUpdate = $state({
  phase: 'idle' as LauncherUpdatePhase,
  version: null as string | null,
  percent: null as number | null,
  error: '',
});

function errorText(failure: unknown, fallback: string): string {
  return typeof failure === 'string' ? failure : fallback;
}

export async function checkForLauncherUpdate(): Promise<void> {
  if (launcherUpdate.phase === 'checking' || launcherUpdate.phase === 'installing') return;
  launcherUpdate.phase = 'checking';
  launcherUpdate.error = '';
  try {
    const version = await checkLauncherUpdate();
    launcherUpdate.version = version;
    launcherUpdate.phase = version ? 'available' : 'latest';
  } catch (failure) {
    launcherUpdate.phase = 'idle';
    launcherUpdate.error = errorText(failure, 'Не удалось проверить обновления');
  }
}

export async function installPendingLauncherUpdate(): Promise<void> {
  if (launcherUpdate.phase !== 'available') return;
  launcherUpdate.phase = 'installing';
  launcherUpdate.percent = null;
  launcherUpdate.error = '';
  try {
    await installLauncherUpdate((percent) => {
      launcherUpdate.percent = percent;
    });
  } catch (failure) {
    launcherUpdate.phase = 'available';
    launcherUpdate.error = errorText(failure, 'Не удалось установить обновление');
  }
}
