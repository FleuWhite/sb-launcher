import type { ServerInfo } from './types';

const SERVER_NAMES =
  'Phoenix|Tucson|Scottdale|Chandler|Brainburg|Saint-Rose|Mesa|Red-Rock|Yuma|Surprise|' +
  'Prescott|Glendale|Kingman|Winslow|Payson|Gilbert|Show Low|Casa-Grande|Page|Sun-City|' +
  'Queen-Creek|Sedona|Holiday|Wednesday|Yava|Faraway|Bumble Bee|Christmas|Mirage|Love|Drake|Space|Home';

const ONLINE_ENDPOINTS = [
  'https://api.arizona-five.com/launcher/servers',
  'https://arz-api-reserve.s-amp.com/launcher/servers',
];

export const DAY_MS = 24 * 60 * 60 * 1000;

interface OnlinePoint {
  time: number;
  online: number;
}

export interface ServerOnline extends OnlinePoint {
  /** Players waiting to join; 0 when there is no queue or the API omits it. */
  queue: number;
  history: OnlinePoint[];
}

interface ApiServer {
  number: number;
  online: number;
  queue?: number | null;
  plotPoints?: OnlinePoint[];
}

export function createInitialServers(): ServerInfo[] {
  return SERVER_NAMES.split('|').map((name, index) => ({ number: index + 1, name }));
}

export function findServer(servers: ServerInfo[], number: number): ServerInfo {
  return servers.find((s) => s.number === number) ?? { number, name: '?' };
}

export async function fetchServerOnline(signal: AbortSignal): Promise<Map<number, ServerOnline>> {
  for (const endpoint of ONLINE_ENDPOINTS) {
    signal.throwIfAborted();
    try {
      const response = await fetch(endpoint, {
        cache: 'no-store',
        signal: AbortSignal.any([signal, AbortSignal.timeout(6000)]),
      });
      if (!response.ok) continue;

      const data: { arizona?: ApiServer[] } = await response.json();
      if (!Array.isArray(data?.arizona)) continue;

      const time = Date.now();
      const onlineByServer = new Map<number, ServerOnline>();
      for (const server of data.arizona) {
        if (!Number.isSafeInteger(server?.number) || server.number <= 0) continue;
        if (!Number.isSafeInteger(server.online) || server.online < 0) continue;

        const history = new Map<number, OnlinePoint>();
        if (Array.isArray(server.plotPoints)) {
          for (const point of server.plotPoints) {
            if (!Number.isSafeInteger(point?.time)) continue;
            if (!Number.isSafeInteger(point.online) || point.online < 0) continue;
            const pointTime = point.time * 1000;
            if (pointTime >= time - DAY_MS && pointTime < time) {
              history.set(pointTime, { time: pointTime, online: point.online });
            }
          }
        }

        onlineByServer.set(server.number, {
          time,
          online: server.online,
          queue: Number.isSafeInteger(server.queue) ? Math.max(0, server.queue ?? 0) : 0,
          history: [...history.values()].sort((a, b) => a.time - b.time),
        });
      }
      if (onlineByServer.size > 0) return onlineByServer;
    } catch {
      // Try the reserve endpoint if the main one fails or returns invalid JSON.
    }
  }
  signal.throwIfAborted();
  throw new Error('Server online data is unavailable');
}
