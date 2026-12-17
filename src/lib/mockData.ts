import { defaultLaunchFlags, type Account } from './types';

function mockAccount(id: string, nick: string, server: number, memory: number): Account {
  return {
    id,
    nick,
    server,
    host: null,
    port: null,
    memory,
    discordRpc: false,
    windowed: true,
    flags: defaultLaunchFlags(),
    cdn: '0,0,0',
    userId: null,
    extraArgs: '',
    note: '',
  };
}

// Placeholder accounts used only when previewing the UI in a plain browser without Tauri.
export const BROWSER_DEMO_ACCOUNTS: Account[] = [
  mockAccount('a1', 'Alex_Mercer', 32, 4096),
  mockAccount('a2', 'Elena_Vance', 32, 4096),
  mockAccount('a3', 'Marcus_Cole', 33, 4096),
  mockAccount('a4', 'Victor_Stone', 31, 4096),
  mockAccount('a5', 'Nadia_Cross', 33, 2048),
  mockAccount('a6', 'Owen_Hayes', 9, 2048),
];
