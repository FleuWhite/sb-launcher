export interface LaunchFlags {
  widescreen: boolean;
  autologin: boolean;
  newGraphics: boolean;
  newGrass: boolean;
  preload: boolean;
  lowPc: boolean;
  cefDirtyRects: boolean;
  authCef: boolean;
  grass: boolean;
  oldResolution: boolean;
  hdr: boolean;
  graphics: boolean;
}

export function defaultLaunchFlags(): LaunchFlags {
  return {
    widescreen: true,
    autologin: true,
    newGraphics: true,
    newGrass: true,
    preload: false,
    lowPc: false,
    cefDirtyRects: false,
    authCef: false,
    grass: false,
    oldResolution: false,
    hdr: false,
    graphics: false,
  };
}

export interface Account {
  id: string;
  nick: string;
  server: number | null;
  host: string | null;
  port: number | null;
  memory: number;
  discordRpc: boolean;
  windowed: boolean;
  flags: LaunchFlags;
  cdn: string;
  userId: string | null;
  extraArgs: string;
  note: string;
  /** Temporary one-off launch kept in memory until explicitly saved. */
  temp?: boolean;
}

export interface AppConfig {
  gameDir: string | null;
  defaultUserId: string | null;
  closeOnLaunch: boolean;
  transparentWindow: boolean;
  checkUpdatesOnStart: boolean;
  accounts: Account[];
}

export interface BuiltinServer {
  number: number;
  name: string;
  host: string;
  port: number;
}

export interface ServerInfo {
  number: number;
  name: string;
  host?: string;
  port?: number;
}

export interface BootstrapState {
  config: AppConfig;
  resolvedGameDir: string | null;
  servers: BuiltinServer[];
  running: Record<string, number>;
}

export interface SaveAccountResponse {
  account: Account;
  accounts: Account[];
}

export interface ImportBatReport {
  imported: number;
  skipped: number;
  errors: string[];
  accounts: Account[];
  resolvedGameDir: string | null;
}

export interface LaunchRequest {
  accountId: string;
  nick: string;
  server: number | null;
  host: string | null;
  port: number | null;
  memory: number;
  discordRpc: boolean;
  windowed: boolean;
  flags: LaunchFlags;
  cdn: string;
  userId: string | null;
  extraArgs: string;
}

export interface LaunchResult {
  pid: number;
  exe: string;
  args: string[];
}

export interface ProcessEventPayload {
  accountId: string;
  running: boolean;
  pid: number | null;
}

export interface LaunchState {
  id: string;
  phase: 'check' | 'start';
}

export type UpdateStatus = 'idle' | 'checking' | 'ok' | 'available' | 'updating' | 'error';

export interface GameFilesReport {
  pendingFiles: number;
  pendingBytes: number;
  updatedFiles: number;
  removedFiles: number;
}

export interface GameUpdateProgress {
  phase: 'manifest' | 'checking' | 'downloading';
  done: number;
  total: number;
}

export interface AccountFormState {
  nick: string;
  server: number;
  customHost: string;
  customPort: string;
  memory: number;
  discordRpc: boolean;
  windowed: boolean;
  flags: LaunchFlags;
  cdn: string;
  extraArgs: string;
}
