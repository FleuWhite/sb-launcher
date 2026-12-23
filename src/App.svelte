<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import SbMark from './components/SbMark.svelte';
  import OnlineChart from './components/OnlineChart.svelte';
  import NewLaunchDialog from './components/NewLaunchDialog.svelte';
  import PlayButton from './components/PlayButton.svelte';
  import SettingsDialog from './components/SettingsDialog.svelte';
  import {
    checkGameFiles as apiCheckGameFiles,
    deleteAccount as apiDeleteAccount,
    getBootstrapState,
    importBatFiles as apiImportBatFiles,
    importBatPaths as apiImportBatPaths,
    launchAccount as apiLaunchAccount,
    listenDragDrop,
    listenGameUpdateProgress,
    listenProcessEvents,
    pickGameDir as apiPickGameDir,
    reorderAccounts as apiReorderAccounts,
    saveAccount as apiSaveAccount,
    setAccountRpc as apiSetAccountRpc,
    setCloseOnLaunch as apiSetCloseOnLaunch,
    setWindowTransparency as apiSetWindowTransparency,
    updateGameFiles as apiUpdateGameFiles,
  } from './lib/api';
  import { BROWSER_DEMO_ACCOUNTS } from './lib/mockData';
  import {
    createInitialServers,
    fetchServerOnline,
    findServer,
    type ServerOnline,
  } from './lib/servers';
  import { hideWindow, isTauriEnv, minimizeWindow } from './lib/window';
  import {
    defaultLaunchFlags,
    type Account,
    type AccountFormState,
    type ImportBatReport,
    type LaunchRequest,
    type LaunchState,
    type ServerInfo,
    type UpdateStatus,
  } from './lib/types';

  const EASING = 'cubic-bezier(0.22, 1, 0.36, 1)';

  const tauriMode = isTauriEnv();
  const reducedMotion =
    typeof window !== 'undefined' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  let servers = $state<ServerInfo[]>(createInitialServers());
  let onlineByServer = $state<Map<number, ServerOnline> | null>(null);
  let accounts = $state<Account[]>(
    tauriMode ? [] : BROWSER_DEMO_ACCOUNTS.map((a) => ({ ...a, flags: { ...a.flags } })),
  );
  let resolvedGameDir = $state<string | null>(tauriMode ? null : 'C:\\Games\\bin\\arizona');
  let closeOnLaunch = $state(false);
  let transparentWindow = $state(!tauriMode);
  let settingsReady = $state(!tauriMode);

  let selectedId = $state<string | null>(tauriMode ? null : (BROWSER_DEMO_ACCOUNTS[0]?.id ?? null));
  let activeSeg = $state<string>('all');
  let activeFilter = $state<string>('all');
  let running = $state<Record<string, boolean>>({});
  let launch = $state<LaunchState | null>(null);
  let launchPct = $state<number>(0);

  let updateStatus = $state<UpdateStatus>(tauriMode ? 'idle' : 'ok');
  let updateTick = $state<number>(0);
  let updatePct = $state<number>(0);
  let updateOpacity = $state<number>(0);
  let pendingBytes = $state<number>(0);

  let settingsOpen = $state(false);
  let settingsButton: HTMLButtonElement;
  let accountMenu = $state<{ accountId: string; left: number; top: number; fromCard: boolean } | null>(
    null,
  );
  let toast = $state<{ text: string; kind: 'ok' | 'err' } | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | undefined;

  let dialogState = $state<'open' | 'closing' | null>(null);
  let dialogMode = $state<'new' | 'edit'>('new');
  let editingId = $state<string | null>(null);
  let confirmDelete = $state<boolean>(false);
  let savedFlash = $state<'in' | 'out' | null>(null);
  let selectionTick = $state<number>(0);
  let formError = $state<string>('');
  let formErrorTick = $state<number>(0);
  interface CardDragState {
    id: string;
    startX: number;
    startY: number;
    x: number;
    y: number;
    offsetX: number;
    offsetY: number;
    width: number;
    height: number;
    active: boolean;
    settling: boolean;
    changed: boolean;
  }

  let bootPhase = $state<'pre' | 'run' | 'done'>(reducedMotion ? 'done' : 'pre');
  let cardDrag = $state<CardDragState | null>(null);
  let suppressCardClick = false;
  let dropOverlay = $state<{ active: boolean; count: number }>({ active: false, count: 0 });

  let form = $state<AccountFormState>({
    nick: '',
    server: 32,
    customHost: '',
    customPort: '',
    memory: 4096,
    discordRpc: false,
    windowed: true,
    flags: defaultLaunchFlags(),
    cdn: '0,0,0',
    extraArgs: '',
  });

  let rootEl = $state<HTMLDivElement | null>(null);
  let gridEl = $state<HTMLElement | null>(null);
  let filterSegEl = $state<HTMLDivElement | null>(null);
  let filterIndEl = $state<HTMLSpanElement | null>(null);

  const timers: ReturnType<typeof setTimeout>[] = [];
  let filterTimer: ReturnType<typeof setTimeout> | undefined;
  let onlineTimer: ReturnType<typeof setTimeout> | undefined;
  const onlineRequests = new AbortController();
  let unlistenProcesses: (() => void) | undefined;
  let unlistenDragDrop: (() => void) | undefined;
  let unlistenGameUpdate: (() => void) | undefined;
  let lastIndClip = '';

  function later(fn: () => void, ms: number) {
    timers.push(setTimeout(fn, ms));
  }

  function showToast(text: string, kind: 'ok' | 'err' = 'ok') {
    toast = { text, kind };
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toast = null;
    }, kind === 'err' ? 5000 : 3200);
  }

  function formatErr(err: unknown): string {
    return typeof err === 'string' ? err : err instanceof Error ? err.message : String(err);
  }

  function queryAll(selector: string): HTMLElement[] {
    return rootEl ? Array.from(rootEl.querySelectorAll<HTMLElement>(selector)) : [];
  }

  function initials(nick: string): string {
    return nick
      .split('_')
      .map((part) => part[0] ?? '')
      .join('')
      .slice(0, 2)
      .toUpperCase();
  }

  function mergePersistedAccounts(persisted: Account[]): Account[] {
    const temps = accounts.filter((a) => a.temp);
    return [...persisted, ...temps];
  }

  interface FilterDef {
    key: string;
    label: string;
    match: (account: Account) => boolean;
  }

  const topServerNumbers = $derived.by(() => {
    const counts = new Map<number, number>();
    for (const acc of accounts) {
      if (acc.server !== null) {
        counts.set(acc.server, (counts.get(acc.server) ?? 0) + 1);
      }
    }
    const sorted = Array.from(counts.entries())
      .sort((a, b) => b[1] - a[1] || a[0] - b[0])
      .map(([n]) => n);
    const result: number[] = [];
    for (const n of [...sorted, 32, 33]) {
      if (!result.includes(n) && result.length < 2) {
        result.push(n);
      }
    }
    return result;
  });

  const filterDefs = $derived<FilterDef[]>([
    { key: 'all', label: 'Все', match: () => true },
    ...topServerNumbers.map((num) => ({
      key: `s${num}`,
      label: findServer(servers, num).name,
      match: (a: Account) => a.server === num,
    })),
    { key: 'run', label: 'В игре', match: (a) => !!running[a.id] },
  ]);

  function getFilterFn(key: string): (account: Account) => boolean {
    return filterDefs.find((f) => f.key === key)?.match ?? (() => true);
  }

  const visibleAccounts = $derived(accounts.filter(getFilterFn(activeFilter)));
  const currentAccount = $derived(accounts.find((a) => a.id === selectedId) ?? null);
  const currentServer = $derived(
    currentAccount?.server != null ? findServer(servers, currentAccount.server) : null,
  );

  const currentOnline = $derived(
    currentServer ? onlineByServer?.get(currentServer.number) : undefined,
  );

  const isSelectedRunning = $derived(!!(currentAccount && running[currentAccount.id]));
  const selectedLaunchPhase = $derived(
    launch && launch.id === currentAccount?.id ? launch.phase : null,
  );
  const playPhase = $derived(selectedLaunchPhase ?? (isSelectedRunning ? 'running' : 'idle'));
  const playDisabled = $derived(
    !currentAccount || isSelectedRunning || !!launch || updateStatus === 'updating',
  );

  const updateMeta = $derived.by(() => {
    if (!resolvedGameDir) {
      return { dot: 'var(--status-err)', text: 'Указать папку игры' };
    }
    return {
      idle: { dot: 'var(--text-muted)', text: 'Проверить файлы игры' },
      checking: { dot: 'var(--text-muted)', text: 'Сверяю файлы игры' },
      ok: { dot: 'var(--status-ok)', text: 'Файлы игры актуальны' },
      available: { dot: 'var(--accent)', text: `Обновить игру · ${formatSize(pendingBytes)}` },
      updating: { dot: 'var(--accent)', text: `Обновляю игру · ${Math.floor(updatePct * 100)}%` },
      error: { dot: 'var(--status-err)', text: 'Файлы не проверены' },
    }[updateStatus];
  });

  const updateLabel = $derived.by(() => {
    if (!resolvedGameDir) return 'Указать папку игры';
    if (updateStatus === 'available') return 'Скачать обновление игры';
    if (updateStatus === 'error') return 'Повторить проверку файлов игры';
    return 'Проверить файлы игры';
  });

  function formatSize(bytes: number): string {
    const mb = bytes / (1024 * 1024);
    if (mb < 1024) return `${Math.max(1, Math.round(mb))} МБ`;
    return `${(mb / 1024).toFixed(1).replace('.', ',')} ГБ`;
  }

  function captureRects(): Record<string, DOMRect> {
    const map: Record<string, DOMRect> = {};
    for (const el of queryAll('[data-id]')) {
      const id = el.getAttribute('data-id');
      if (id) map[id] = el.getBoundingClientRect();
    }
    return map;
  }

  function runFlip(before: Record<string, DOMRect>) {
    if (reducedMotion) return;
    let entered = 0;
    for (const el of queryAll('[data-id]')) {
      el.getAnimations().forEach((anim) => anim.cancel());
      const id = el.getAttribute('data-id');
      const prev = id ? before[id] : undefined;
      const next = el.getBoundingClientRect();
      if (prev) {
        const dx = prev.left - next.left;
        const dy = prev.top - next.top;
        if (Math.abs(dx) > 0.5 || Math.abs(dy) > 0.5) {
          el.animate(
            [{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'none' }],
            { duration: 360, easing: EASING },
          );
        }
      } else {
        el.animate(
          [
            { opacity: 0, transform: 'translateY(8px) scale(0.98)' },
            { opacity: 1, transform: 'none' },
          ],
          { duration: 280, delay: 60 + entered * 28, easing: EASING, fill: 'backwards' },
        );
        entered += 1;
      }
    }
  }

  async function relayout(mutate: () => void) {
    const before = captureRects();
    mutate();
    await tick();
    runFlip(before);
  }

  function placeFilterIndicator(animate: boolean) {
    if (!filterIndEl || !filterSegEl) return;
    const btn = filterSegEl.querySelector<HTMLButtonElement>('button[aria-pressed="true"]');
    if (!btn) return;
    const left = btn.offsetLeft - filterIndEl.offsetLeft;
    const right = filterIndEl.offsetWidth - left - btn.offsetWidth;
    const clip = `inset(0px ${right}px 0px ${left}px round 6px)`;
    if (lastIndClip === clip) return;
    lastIndClip = clip;

    if (!animate || reducedMotion) {
      filterIndEl.style.transition = 'none';
      filterIndEl.style.clipPath = clip;
      void filterIndEl.offsetWidth;
      filterIndEl.style.transition = '';
    } else {
      filterIndEl.style.clipPath = clip;
    }
  }

  $effect(() => {
    // Keep active segment valid when server filter tabs recompute.
    if (!filterDefs.some((f) => f.key === activeSeg)) {
      activeSeg = 'all';
      activeFilter = 'all';
    }
    void activeSeg;
    void accounts.length;
    void running;
    tick().then(() => placeFilterIndicator(bootPhase !== 'pre'));
  });

  function setFilter(key: string) {
    if (key === activeSeg) return;
    const keep = getFilterFn(key);
    const outgoing = queryAll('[data-id]').filter((el) => {
      const id = el.getAttribute('data-id');
      const account = accounts.find((a) => a.id === id);
      return account && !keep(account);
    });

    activeSeg = key;
    clearTimeout(filterTimer);

    if (reducedMotion || outgoing.length === 0) {
      void relayout(() => {
        activeFilter = key;
      });
      return;
    }

    for (const el of outgoing) {
      el.animate(
        [
          { opacity: 1, transform: 'none' },
          { opacity: 0, transform: 'scale(0.96)' },
        ],
        { duration: 140, easing: EASING, fill: 'forwards' },
      );
    }

    filterTimer = setTimeout(() => {
      if (activeSeg === activeFilter) {
        queryAll('[data-id]').forEach((el) => el.getAnimations().forEach((a) => a.cancel()));
      } else {
        void relayout(() => {
          activeFilter = activeSeg;
        });
      }
    }, 140);
  }

  function openAccountMenuAt(accountId: string, clientX: number, clientY: number, fromCard: boolean) {
    const menuWidth = 176;
    const menuHeight = fromCard ? 132 : 96;
    const left = Math.max(12, Math.min(clientX, window.innerWidth - menuWidth - 12));
    const top = Math.max(12, Math.min(clientY, window.innerHeight - menuHeight - 12));
    accountMenu = { accountId, left, top, fromCard };
  }

  function toggleSelectedAccountMenu(e: MouseEvent) {
    e.stopPropagation();
    if (!currentAccount) return;
    if (accountMenu && !accountMenu.fromCard && accountMenu.accountId === currentAccount.id) {
      accountMenu = null;
      return;
    }
    const btn = e.currentTarget as HTMLElement;
    const rect = btn.getBoundingClientRect();
    const menuWidth = 176;
    openAccountMenuAt(currentAccount.id, rect.right - menuWidth, rect.bottom + 6, false);
  }

  function handleCardContextMenu(e: MouseEvent, account: Account) {
    e.preventDefault();
    e.stopPropagation();
    selectAccount(account.id);
    openAccountMenuAt(account.id, e.clientX, e.clientY, true);
  }

  const menuAccount = $derived(
    accountMenu ? (accounts.find((a) => a.id === accountMenu?.accountId) ?? null) : null,
  );

  function toLaunchRequest(account: Account): LaunchRequest {
    return {
      accountId: account.id,
      nick: account.nick,
      server: account.server,
      host: account.host,
      port: account.port,
      memory: account.memory,
      discordRpc: account.discordRpc,
      windowed: account.windowed,
      flags: account.flags,
      cdn: account.cdn,
      userId: account.userId,
      extraArgs: account.extraArgs,
    };
  }

  async function startLaunch(id: string | null) {
    if (!id || running[id] || launch) return;
    const account = accounts.find((a) => a.id === id);
    if (!account) return;

    if (!tauriMode) {
      launch = { id, phase: 'check' };
      launchPct = 0.06;
      later(() => {
        launchPct = 0.4;
      }, reducedMotion ? 0 : 40);
      later(() => {
        launch = { id, phase: 'start' };
        launchPct = 0.85;
      }, reducedMotion ? 10 : 900);
      later(() => {
        launch = null;
        launchPct = 1;
        running = { ...running, [id]: true };
      }, reducedMotion ? 20 : 1800);
      return;
    }

    launch = { id, phase: 'check' };
    launchPct = 0.12;
    later(() => {
      if (launch?.id === id) {
        launch = { id, phase: 'start' };
        launchPct = Math.max(launchPct, 0.72);
      }
    }, reducedMotion ? 0 : 180);

    try {
      await apiLaunchAccount(toLaunchRequest(account));
      launchPct = 1;
      later(() => {
        if (launch?.id === id) {
          launch = null;
        }
        running = { ...running, [id]: true };
      }, reducedMotion ? 0 : 280);
    } catch (err) {
      launch = null;
      launchPct = 0;
      showToast(formatErr(err), 'err');
    }
  }

  async function toggleSelectedRpc() {
    if (!currentAccount) return;
    const nextRpc = !currentAccount.discordRpc;
    const targetId = currentAccount.id;

    if (currentAccount.temp || !tauriMode) {
      accounts = accounts.map((a) => (a.id === targetId ? { ...a, discordRpc: nextRpc } : a));
      return;
    }

    try {
      const updated = await apiSetAccountRpc(targetId, nextRpc);
      accounts = mergePersistedAccounts(updated);
    } catch (err) {
      showToast(formatErr(err), 'err');
    }
  }

  function selectAccount(id: string) {
    if (id === selectedId) return;
    selectedId = id;
    confirmDelete = false;
    savedFlash = null;
    selectionTick += 1;
  }

  function deleteSelected() {
    const target = currentAccount;
    if (!target) return;
    const id = target.id;
    const cardEl = queryAll(`[data-id="${id}"]`)[0];

    const commitDelete = async () => {
      try {
        if (tauriMode && !target.temp) {
          const updated = await apiDeleteAccount(id);
          await relayout(() => {
            accounts = mergePersistedAccounts(updated);
            selectedId = accounts[0]?.id ?? null;
            confirmDelete = false;
            selectionTick += 1;
          });
        } else {
          await relayout(() => {
            const rest = accounts.filter((a) => a.id !== id);
            accounts = rest;
            selectedId = rest[0]?.id ?? null;
            confirmDelete = false;
            selectionTick += 1;
          });
        }
      } catch (err) {
        showToast(formatErr(err), 'err');
      }
    };

    if (!cardEl || reducedMotion) {
      void commitDelete();
      return;
    }

    cardEl.animate(
      [
        { opacity: 1, transform: 'none' },
        { opacity: 0, transform: 'scale(0.96)' },
      ],
      { duration: 180, easing: EASING, fill: 'forwards' },
    );
    later(() => void commitDelete(), 180);
  }

  function openNewDialog() {
    dialogMode = 'new';
    editingId = null;
    formError = '';
    formErrorTick = 0;
    form = {
      nick: '',
      server: currentAccount?.server ?? 32,
      customHost: '',
      customPort: '',
      memory: 4096,
      discordRpc: false,
      windowed: true,
      flags: defaultLaunchFlags(),
      cdn: '0,0,0',
      extraArgs: '',
    };
    dialogState = 'open';
  }

  function openEditDialog(targetAccount: Account | null = currentAccount) {
    if (!targetAccount) return;
    accountMenu = null;
    dialogMode = 'edit';
    editingId = targetAccount.id;
    formError = '';
    formErrorTick = 0;
    form = {
      nick: targetAccount.nick,
      server: targetAccount.server ?? 32,
      customHost: targetAccount.host ?? '',
      customPort: targetAccount.port ? String(targetAccount.port) : '',
      memory: targetAccount.memory,
      discordRpc: targetAccount.discordRpc,
      windowed: targetAccount.windowed,
      flags: { ...targetAccount.flags },
      cdn: targetAccount.cdn || '0,0,0',
      extraArgs: targetAccount.extraArgs || '',
    };
    dialogState = 'open';
  }

  function closeDialog() {
    if (dialogState !== 'open') return;
    if (reducedMotion) {
      dialogState = null;
      return;
    }
    dialogState = 'closing';
    later(() => {
      dialogState = null;
    }, 180);
  }

  function updateForm(patch: Partial<AccountFormState>) {
    form = { ...form, ...patch };
    if (patch.nick !== undefined) {
      formError = '';
    }
  }

  function validateForm(): Account | null {
    const nick = form.nick.trim();
    if (nick.length < 3 || nick.length > 24 || !/^[A-Za-z0-9_[\].$=@]+$/.test(nick)) {
      formError = 'Ник: 3–24 символа латиницей (например, Name_Surname)';
      formErrorTick += 1;
      return null;
    }

    const customHost = form.customHost.trim();
    const parsedPort = form.customPort.trim() ? Number(form.customPort.trim()) : null;
    if (parsedPort !== null && (!Number.isInteger(parsedPort) || parsedPort < 1 || parsedPort > 65535)) {
      formError = 'Порт должен быть числом от 1 до 65535';
      formErrorTick += 1;
      return null;
    }

    const existing = editingId ? accounts.find((a) => a.id === editingId) : undefined;
    return {
      id: existing?.id ?? `n${Date.now()}`,
      nick,
      server: customHost ? null : form.server,
      host: customHost || null,
      port: parsedPort,
      memory: form.memory,
      discordRpc: form.discordRpc,
      windowed: form.windowed,
      flags: { ...form.flags },
      cdn: form.cdn.trim() || '0,0,0',
      userId: existing?.userId ?? null,
      extraArgs: form.extraArgs.trim(),
      note: existing?.note ?? '',
    };
  }

  async function submitDialog(tempLaunch: boolean): Promise<string | null> {
    const candidate = validateForm();
    if (!candidate) return null;

    if (tempLaunch) {
      const tempAccount: Account = { ...candidate, temp: true };
      await relayout(() => {
        accounts = [...accounts, tempAccount];
        selectedId = tempAccount.id;
        activeSeg = 'all';
        activeFilter = 'all';
        confirmDelete = false;
        savedFlash = null;
        selectionTick += 1;
      });
      closeDialog();
      return tempAccount.id;
    }

    // Save or edit persisted account.
    const isEditingTemp = editingId ? accounts.find((a) => a.id === editingId)?.temp : false;
    if (tauriMode) {
      try {
        const toPersist: Account = {
          ...candidate,
          id: dialogMode === 'edit' && !isEditingTemp ? candidate.id : '',
          temp: false,
        };
        const res = await apiSaveAccount(toPersist);
        await relayout(() => {
          const filteredTemps = accounts.filter((a) => a.temp && a.id !== editingId);
          accounts = [...res.accounts, ...filteredTemps];
          selectedId = res.account.id;
          activeSeg = 'all';
          activeFilter = 'all';
          confirmDelete = false;
          savedFlash = null;
          selectionTick += 1;
        });
        closeDialog();
        return res.account.id;
      } catch (err) {
        formError = formatErr(err);
        formErrorTick += 1;
        return null;
      }
    }

    await relayout(() => {
      if (dialogMode === 'edit') {
        accounts = accounts.map((a) => (a.id === editingId ? { ...candidate, temp: false } : a));
      } else {
        accounts = [...accounts, { ...candidate, temp: false }];
      }
      selectedId = candidate.id;
      activeSeg = 'all';
      activeFilter = 'all';
      confirmDelete = false;
      savedFlash = null;
      selectionTick += 1;
    });
    closeDialog();
    return candidate.id;
  }

  async function saveTemporary() {
    const target = currentAccount;
    if (!target || !target.temp) return;
    const oldId = target.id;

    if (tauriMode) {
      try {
        const res = await apiSaveAccount({ ...target, id: '', temp: false });
        const wasRunning = running[oldId];
        if (wasRunning) {
          const nextRunning = { ...running };
          delete nextRunning[oldId];
          nextRunning[res.account.id] = true;
          running = nextRunning;
        }
        accounts = [...res.accounts, ...accounts.filter((a) => a.temp && a.id !== oldId)];
        selectedId = res.account.id;
      } catch (err) {
        showToast(formatErr(err), 'err');
        return;
      }
    } else {
      accounts = accounts.map((a) => (a.id === oldId ? { ...a, temp: false } : a));
    }

    savedFlash = 'in';
    later(() => {
      if (savedFlash) savedFlash = 'out';
    }, 1400);
    later(() => {
      savedFlash = null;
    }, 1600);
  }

  async function chooseGameDir() {
    const picked = await apiPickGameDir();
    if (picked) {
      resolvedGameDir = picked;
      void runGameCheck();
    }
    return picked;
  }

  async function updateCloseOnLaunch(enabled: boolean) {
    if (tauriMode) await apiSetCloseOnLaunch(enabled);
    closeOnLaunch = enabled;
  }

  async function updateWindowTransparency(enabled: boolean) {
    if (tauriMode) await apiSetWindowTransparency(enabled);
    transparentWindow = enabled;
  }

  async function handlePickGameDir() {
    if (!tauriMode) {
      showToast('Выбор папки доступен в десктопном окне Tauri', 'err');
      return;
    }
    try {
      if (await chooseGameDir()) showToast('Папка игры сохранена', 'ok');
    } catch (err) {
      showToast(formatErr(err), 'err');
    }
  }

  async function applyImportReport(report: ImportBatReport) {
    if (report.resolvedGameDir && report.resolvedGameDir !== resolvedGameDir) {
      resolvedGameDir = report.resolvedGameDir;
      void runGameCheck();
    }
    await relayout(() => {
      accounts = mergePersistedAccounts(report.accounts);
      if (!selectedId && accounts[0]) {
        selectedId = accounts[0].id;
        selectionTick += 1;
      }
    });

    if (report.imported > 0) {
      const parts = [`Импортировано: ${report.imported}`];
      if (report.skipped > 0) parts.push(`дублей: ${report.skipped}`);
      if (report.errors.length > 0) parts.push(`ошибок: ${report.errors.length}`);
      showToast(parts.join(' · '), 'ok');
    } else if (report.errors.length > 0) {
      showToast(report.errors[0], 'err');
    } else if (report.skipped > 0) {
      showToast(`Все выбранные аккаунты уже есть в списке (${report.skipped})`, 'ok');
    }
  }

  async function importBatFromPicker() {
    const report = await apiImportBatFiles();
    if (!report) return false;
    await applyImportReport(report);
    return true;
  }

  async function handleImportBat() {
    if (!tauriMode) {
      showToast('Импорт .bat доступен в десктопном окне Tauri', 'err');
      return;
    }
    try {
      await importBatFromPicker();
    } catch (err) {
      showToast(formatErr(err), 'err');
    }
  }

  async function handleDroppedPaths(paths: string[]) {
    if (!tauriMode || paths.length === 0) return;
    try {
      const report = await apiImportBatPaths(paths);
      await applyImportReport(report);
    } catch (err) {
      showToast(formatErr(err), 'err');
    }
  }

  const draggedAccount = $derived(
    cardDrag?.active ? (accounts.find((a) => a.id === cardDrag?.id) ?? null) : null,
  );

  function captureLayoutRects(): Record<string, { left: number; top: number }> {
    const map: Record<string, { left: number; top: number }> = {};
    for (const el of queryAll('[data-id]')) {
      const id = el.getAttribute('data-id');
      if (id) {
        map[id] = { left: el.offsetLeft, top: el.offsetTop };
      }
    }
    return map;
  }

  function runDragFlip(before: Record<string, { left: number; top: number }>, draggedId: string) {
    if (reducedMotion) return;
    for (const el of queryAll('[data-id]')) {
      const id = el.getAttribute('data-id');
      if (!id || id === draggedId) continue;
      const prev = before[id];
      if (!prev) continue;
      const dx = prev.left - el.offsetLeft;
      const dy = prev.top - el.offsetTop;
      if (Math.abs(dx) > 0.5 || Math.abs(dy) > 0.5) {
        el.getAnimations().forEach((anim) => anim.cancel());
        el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'none' }], {
          duration: 260,
          easing: EASING,
        });
      }
    }
  }

  function findSlotTargetAt(clientX: number, clientY: number, draggedId: string): string | null {
    if (!gridEl) return null;
    const gridRect = gridEl.getBoundingClientRect();
    const relX = clientX - gridRect.left;
    const relY = clientY - gridRect.top + gridEl.scrollTop;

    for (const el of queryAll('[data-id]')) {
      const id = el.getAttribute('data-id');
      if (!id || id === 'new' || id === 'import-bat' || id === draggedId) continue;
      const left = el.offsetLeft;
      const top = el.offsetTop;
      const right = left + el.offsetWidth;
      const bottom = top + el.offsetHeight;
      if (relX >= left && relX <= right && relY >= top && relY <= bottom) {
        const candidate = accounts.find((a) => a.id === id);
        if (candidate && !candidate.temp) {
          return id;
        }
      }
    }
    return null;
  }

  function handleCardPointerDown(e: PointerEvent, account: Account) {
    if (e.button !== 0 || account.temp || cardDrag?.settling) return;
    if ((e.target as HTMLElement | null)?.closest('button')) return;
    const el = e.currentTarget as HTMLElement;
    const rect = el.getBoundingClientRect();
    cardDrag = {
      id: account.id,
      startX: e.clientX,
      startY: e.clientY,
      x: rect.left,
      y: rect.top,
      offsetX: e.clientX - rect.left,
      offsetY: e.clientY - rect.top,
      width: rect.width,
      height: rect.height,
      active: false,
      settling: false,
      changed: false,
    };
  }

  function handleWindowPointerMove(e: PointerEvent) {
    if (!cardDrag || cardDrag.settling) return;
    const dx = e.clientX - cardDrag.startX;
    const dy = e.clientY - cardDrag.startY;
    if (!cardDrag.active) {
      if (Math.hypot(dx, dy) < 6) return;
      cardDrag = { ...cardDrag, active: true };
      suppressCardClick = true;
      accountMenu = null;
      selectAccount(cardDrag.id);
    }

    const nextX = e.clientX - cardDrag.offsetX;
    const nextY = e.clientY - cardDrag.offsetY;
    cardDrag = {
      ...cardDrag,
      x: nextX,
      y: nextY,
    };

    const centerX = nextX + cardDrag.width / 2;
    const centerY = nextY + cardDrag.height / 2;
    const targetId = findSlotTargetAt(centerX, centerY, cardDrag.id);

    if (targetId) {
      const draggedId = cardDrag.id;
      const fromIdx = accounts.findIndex((a) => a.id === draggedId);
      const toIdx = accounts.findIndex((a) => a.id === targetId);
      if (fromIdx !== -1 && toIdx !== -1 && fromIdx !== toIdx) {
        const before = captureLayoutRects();
        cardDrag = { ...cardDrag, changed: true };
        const next = accounts.slice();
        const [moved] = next.splice(fromIdx, 1);
        next.splice(toIdx, 0, moved);
        accounts = next;
        void tick().then(() => runDragFlip(before, draggedId));
      }
    }
  }

  async function finishCardDrag() {
    if (!cardDrag || cardDrag.settling) return;
    const finished = cardDrag;

    if (!finished.active) {
      cardDrag = null;
      return;
    }

    later(() => {
      suppressCardClick = false;
    }, 60);

    const slotEl = queryAll(`[data-id="${finished.id}"]`)[0];
    if (slotEl && !reducedMotion) {
      const slotRect = slotEl.getBoundingClientRect();
      cardDrag = {
        ...finished,
        x: slotRect.left,
        y: slotRect.top,
        settling: true,
      };
      later(() => {
        if (cardDrag?.id === finished.id && cardDrag.settling) {
          cardDrag = null;
        }
      }, 210);
    } else {
      cardDrag = null;
    }

    if (!finished.changed) return;
    const orderedIds = accounts.filter((a) => !a.temp).map((a) => a.id);
    if (tauriMode) {
      try {
        const updated = await apiReorderAccounts(orderedIds);
        accounts = mergePersistedAccounts(updated);
      } catch (err) {
        showToast(formatErr(err), 'err');
      }
    }
  }

  function handleStatusClick() {
    if (!resolvedGameDir) {
      void handlePickGameDir();
      return;
    }
    if (updateStatus === 'available') {
      void runGameUpdate();
    } else {
      void runGameCheck();
    }
  }

  function setUpdateStatus(next: UpdateStatus) {
    if (updateStatus !== next) {
      updateStatus = next;
      updateTick += 1;
    }
  }

  function startUpdateLine() {
    updateOpacity = 1;
    updatePct = 0;
  }

  function finishUpdateLine() {
    updatePct = 1;
    later(() => {
      updateOpacity = 0;
    }, 320);
    later(() => {
      if (updateStatus !== 'checking' && updateStatus !== 'updating') updatePct = 0;
    }, 700);
  }

  async function runGameCheck() {
    if (!resolvedGameDir || updateStatus === 'checking' || updateStatus === 'updating') return;
    setUpdateStatus('checking');
    startUpdateLine();

    if (!tauriMode) {
      later(() => {
        updatePct = 1;
      }, 30);
      later(() => {
        setUpdateStatus('ok');
        finishUpdateLine();
      }, 1500);
      return;
    }

    try {
      const report = await apiCheckGameFiles();
      pendingBytes = report.pendingBytes;
      setUpdateStatus(report.pendingFiles > 0 ? 'available' : 'ok');
    } catch (err) {
      setUpdateStatus('error');
      showToast(formatErr(err), 'err');
    }
    finishUpdateLine();
  }

  async function runGameUpdate() {
    if (!tauriMode || updateStatus === 'checking' || updateStatus === 'updating') return;
    setUpdateStatus('updating');
    startUpdateLine();
    try {
      const report = await apiUpdateGameFiles();
      pendingBytes = 0;
      setUpdateStatus('ok');
      if (report.updatedFiles > 0 || report.removedFiles > 0) {
        showToast(`Игра обновлена, файлов: ${report.updatedFiles + report.removedFiles}`, 'ok');
      }
    } catch (err) {
      setUpdateStatus('error');
      showToast(formatErr(err), 'err');
    }
    finishUpdateLine();
  }

  onMount(() => {
    placeFilterIndicator(false);

    if (tauriMode) {
      void (async () => {
        try {
          unlistenGameUpdate = await listenGameUpdateProgress((progress) => {
            if (updateStatus !== 'checking' && updateStatus !== 'updating') return;
            // During an update the check phase is short; the bar tracks the download.
            if (updateStatus === 'updating' && progress.phase !== 'downloading') return;
            if (progress.total > 0) updatePct = Math.min(1, progress.done / progress.total);
          });

          const state = await getBootstrapState();
          if (state) {
            resolvedGameDir = state.resolvedGameDir;
            closeOnLaunch = state.config.closeOnLaunch;
            transparentWindow = state.config.transparentWindow ?? true;
            settingsReady = true;
            accounts = state.config.accounts;
            selectedId = state.config.accounts[0]?.id ?? null;
            const initialRunning: Record<string, boolean> = {};
            for (const id of Object.keys(state.running)) {
              initialRunning[id] = true;
            }
            running = initialRunning;

            servers = state.servers;
            if (state.resolvedGameDir && state.config.checkUpdatesOnStart) void runGameCheck();
          }
        } catch (err) {
          showToast(formatErr(err), 'err');
        }

        unlistenProcesses = await listenProcessEvents((payload) => {
          if (payload.running) {
            running = { ...running, [payload.accountId]: true };
          } else {
            const next = { ...running };
            delete next[payload.accountId];
            running = next;
          }
        });

        unlistenDragDrop = await listenDragDrop((event) => {
          if (event.type === 'enter') {
            dropOverlay = { active: true, count: event.paths.length };
          } else if (event.type === 'leave') {
            dropOverlay = { active: false, count: 0 };
          } else if (event.type === 'drop') {
            dropOverlay = { active: false, count: 0 };
            void handleDroppedPaths(event.paths);
          }
        });
      })();
    }

    let bootStarted = false;
    const startBoot = () => {
      if (bootStarted) return;
      bootStarted = true;
      lastIndClip = '';
      placeFilterIndicator(false);
      if (reducedMotion) return;
      requestAnimationFrame(() => {
        requestAnimationFrame(() => {
          bootPhase = 'run';
          later(() => {
            bootPhase = 'done';
          }, 1600);
        });
      });
    };

    if (document.fonts?.ready) {
      document.fonts.ready.then(startBoot);
    }
    later(startBoot, 900);

    const refreshOnline = async () => {
      try {
        onlineByServer = await fetchServerOnline(onlineRequests.signal);
      } catch {
        if (!onlineRequests.signal.aborted) onlineByServer ??= new Map();
      }
      if (!onlineRequests.signal.aborted) onlineTimer = setTimeout(refreshOnline, 60_000);
    };
    void refreshOnline();
  });

  onDestroy(() => {
    timers.forEach(clearTimeout);
    clearTimeout(filterTimer);
    clearTimeout(toastTimer);
    clearTimeout(onlineTimer);
    onlineRequests.abort();
    unlistenProcesses?.();
    unlistenDragDrop?.();
    unlistenGameUpdate?.();
  });
</script>

<svelte:window
  onclick={() => {
    if (accountMenu) accountMenu = null;
  }}
  onpointermove={handleWindowPointerMove}
  onpointerup={() => void finishCardDrag()}
  onpointercancel={() => void finishCardDrag()}
  onkeydown={(e) => {
    if (e.key === 'Escape') {
      if (accountMenu) accountMenu = null;
    }
  }}
/>

<div
  bind:this={rootEl}
  class="shell"
  class:web-fallback={!tauriMode}
  class:opaque={!transparentWindow}
  class:dragging-cards={!!(cardDrag?.active && !cardDrag.settling)}
  class:pre={bootPhase === 'pre'}
  class:boot={bootPhase === 'run'}
>
  <div class="win">
    <header class="titlebar" data-tauri-drag-region>
      <SbMark />

      <div bind:this={filterSegEl} class="seg fseg" role="group" aria-label="Фильтр аккаунтов">
        <span bind:this={filterIndEl} class="ind" aria-hidden="true"></span>
        {#each filterDefs as f (f.key)}
          {@const on = activeSeg === f.key}
          <button
            type="button"
            aria-pressed={on}
            class:active={on}
            onclick={() => setFilter(f.key)}
          >
            {f.label}
            <span class="seg-count">{accounts.filter(f.match).length}</span>
          </button>
        {/each}
      </div>

      <span class="spacer" data-tauri-drag-region></span>

      <button
        type="button"
        class="ib upd-btn"
        aria-label={updateLabel}
        aria-busy={updateStatus === 'checking' || updateStatus === 'updating'}
        onclick={handleStatusClick}
      >
        <span class="upd-dot" style:background={updateMeta.dot}></span>
        <span class={updateTick % 2 ? 'swap-b' : 'swap-a'}>{updateMeta.text}</span>
      </button>

      <button
        bind:this={settingsButton}
        type="button"
        class="ib win-btn"
        title="Настройки лаунчера"
        aria-label="Настройки лаунчера"
        aria-haspopup="dialog"
        onclick={() => (settingsOpen = true)}
      >
        <svg
          aria-hidden="true"
          width="16"
          height="16"
          viewBox="0 0 24 24"
          fill="none"
          stroke="#aaa398"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M4 8h9m4 0h3M4 16h3m4 0h9" />
          <circle cx="15" cy="8" r="2" />
          <circle cx="9" cy="16" r="2" />
        </svg>
      </button>

      <button
        type="button"
        class="ib win-btn"
        title="Свернуть"
        aria-label="Свернуть"
        onclick={() => void minimizeWindow()}
      >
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
          <path d="M6 12h12" />
        </svg>
      </button>

      <button
        type="button"
        class="ib win-btn"
        title="Скрыть в трей"
        aria-label="Скрыть в трей"
        onclick={() => void hideWindow()}
      >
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

      <span
        class="tbline"
        aria-hidden="true"
        style:transform="scaleX({updatePct})"
        style:opacity={updateOpacity}
      ></span>
    </header>

    <section class="band">
      <div class="sel-col">
        <div class={selectionTick % 2 ? 'swap-b' : 'swap-a'}>
          <div class="sel-head">
            <span class="sel-nick">
              {currentAccount ? currentAccount.nick : 'Аккаунтов нет'}
            </span>
            {#if currentAccount?.temp}
              <button type="button" class="ib save-temp-btn" onclick={saveTemporary}>
                Сохранить
              </button>
            {/if}
            {#if savedFlash}
              <span class="saved-flash {savedFlash === 'out' ? 'gone' : 'anim-in'}">
                <svg
                  aria-hidden="true"
                  width="16"
                  height="16"
                  viewBox="0 0 24 24"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.5"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                >
                  <path d="M6 12.5l4 4 8-9" />
                </svg>
                Сохранено
              </span>
            {/if}
            {#if currentAccount}
              <button
                type="button"
                class="ib more-btn"
                class:open={accountMenu?.accountId === currentAccount.id && !accountMenu.fromCard}
                title="Действия с аккаунтом"
                aria-label="Действия с аккаунтом"
                aria-haspopup="menu"
                aria-expanded={accountMenu?.accountId === currentAccount.id && !accountMenu.fromCard}
                onclick={toggleSelectedAccountMenu}
              >
                <svg
                  aria-hidden="true"
                  width="16"
                  height="16"
                  viewBox="0 0 24 24"
                  fill="currentColor"
                >
                  <circle cx="6" cy="12" r="1.5" />
                  <circle cx="12" cy="12" r="1.5" />
                  <circle cx="18" cy="12" r="1.5" />
                </svg>
              </button>
            {/if}
          </div>

          <div class="sel-meta">
            {#if currentAccount}
              {#if currentAccount.server !== null && currentServer}
                <span class="plate">{currentAccount.server}</span>
                <span>
                  {currentServer.name} · {Math.round(currentAccount.memory / 1024)} ГБ{currentAccount.temp
                    ? ' · не сохранён'
                    : ''}
                </span>
              {:else}
                <span class="plate">IP</span>
                <span>
                  {currentAccount.host ?? '—'} · {Math.round(currentAccount.memory / 1024)} ГБ{currentAccount.temp
                    ? ' · не сохранён'
                    : ''}
                </span>
              {/if}
            {:else}
              <span>Импортируй .bat или нажми «Новый запуск»</span>
            {/if}
          </div>
        </div>

        <span class="spacer"></span>

        {#if confirmDelete && currentAccount}
          <div class="confirm-row anim-in">
            <span class="confirm-text">Удалить из списка?</span>
            <button type="button" class="del-btn" onclick={deleteSelected}>Удалить</button>
            <button type="button" class="ib cancel-btn" onclick={() => (confirmDelete = false)}>
              Отмена
            </button>
          </div>
        {:else}
          <div class="play-row anim-in">
            <PlayButton
              phase={playPhase}
              progress={selectedLaunchPhase ? launchPct : isSelectedRunning ? 1 : 0}
              disabled={playDisabled}
              onclick={() => void startLaunch(selectedId)}
            />

            <span class="rpc-label">Discord RPC</span>
            <button
              type="button"
              role="switch"
              aria-checked={currentAccount?.discordRpc ?? false}
              aria-label="Discord RPC"
              class="sw"
              class:on={currentAccount?.discordRpc ?? false}
              disabled={!currentAccount}
              onclick={() => void toggleSelectedRpc()}
            >
              <i></i>
            </button>
          </div>
        {/if}
      </div>

      <OnlineChart
        data={currentOnline}
        serverLabel={currentServer ? `${currentServer.name}[${currentServer.number}]` : null}
        loading={onlineByServer === null}
        {reducedMotion}
      />
    </section>

    <main bind:this={gridEl} class="grid">
      {#each visibleAccounts as account, index (account.id)}
        {@const server = account.server !== null ? findServer(servers, account.server) : null}
        {@const starting = !!(launch && launch.id === account.id)}
        {@const isRun = !!running[account.id]}
        {@const arcOffset = (100 * (1 - (starting ? launchPct : 0))).toFixed(1)}
        <div
          class="card"
          class:on={account.id === selectedId}
          class:drag-slot={cardDrag?.active && cardDrag.id === account.id}
          data-id={account.id}
          role="button"
          tabindex="0"
          style:animation-delay="{180 + index * 36}ms"
          onpointerdown={(e) => handleCardPointerDown(e, account)}
          onclick={() => {
            if (suppressCardClick) return;
            selectAccount(account.id);
          }}
          oncontextmenu={(e) => handleCardContextMenu(e, account)}
          onkeydown={(e) => {
            if (e.key === 'Enter' || e.key === ' ') {
              e.preventDefault();
              selectAccount(account.id);
            }
          }}
        >
          <span class="avatar">{initials(account.nick)}</span>

          <span class="card-info">
            <span class="card-nick">{account.nick}</span>
            <span class="card-srv">
              <span class="plate">{account.server ?? 'IP'}</span>
              <span class="card-srv-name">{server ? server.name : (account.host ?? '—')}</span>
            </span>
          </span>

          {#if starting}
            <span class="anim-in card-ring" role="img" aria-label="Запуск">
              <svg aria-hidden="true" width="20" height="20" viewBox="0 0 20 20">
                <circle
                  cx="10"
                  cy="10"
                  r="8"
                  fill="none"
                  stroke="rgba(239, 233, 222, 0.12)"
                  stroke-width="2"
                />
                <circle
                  class="arc"
                  cx="10"
                  cy="10"
                  r="8"
                  fill="none"
                  stroke="#efe9de"
                  stroke-width="2"
                  stroke-linecap="round"
                  pathLength="100"
                  stroke-dasharray="100"
                  style:stroke-dashoffset={arcOffset}
                />
              </svg>
            </span>
          {:else if isRun}
            <span class="anim-in card-running">
              <span class="run-dot-wrap">
                <span class="ping"></span>
                <span class="run-dot"></span>
              </span>
              в игре
            </span>
          {:else}
            <button
              type="button"
              class="pb"
              aria-label="Играть за {account.nick}"
              onclick={(e) => {
                e.stopPropagation();
                selectAccount(account.id);
                void startLaunch(account.id);
              }}
            >
              <svg aria-hidden="true" width="12" height="12" viewBox="0 0 24 24" fill="currentColor">
                <path d="M7 4.5v15l12.5-7.5z" />
              </svg>
            </button>
          {/if}
        </div>
      {/each}

      {#if activeFilter === 'run' && visibleAccounts.length === 0}
        <div class="empty-running anim-in">Сейчас никто не в игре</div>
      {/if}

      <button
        type="button"
        class="card new-card"
        data-id="new"
        style:animation-delay="{180 + visibleAccounts.length * 36}ms"
        onclick={openNewDialog}
      >
        <span class="new-icon">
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
            <path d="M12 6v12M6 12h12" />
          </svg>
        </span>
        <span class="new-copy">
          <span class="new-title">Новый запуск</span>
          <span class="new-sub">свой ник и сервер</span>
        </span>
      </button>

      {#if accounts.length === 0}
        <button
          type="button"
          class="card new-card"
          data-id="import-bat"
          style:animation-delay="216ms"
          onclick={handleImportBat}
        >
          <span class="new-icon">
            <svg
              aria-hidden="true"
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="#aaa398"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path d="M12 4v11m0 0l-4-4m4 4l4-4M5 18h14" />
            </svg>
          </span>
          <span class="new-copy">
            <span class="new-title">Импорт из .bat</span>
            <span class="new-sub">перенести аккаунты</span>
          </span>
        </button>
      {/if}
    </main>

    {#if accountMenu && menuAccount}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div
        class="ctx-menu anim-in"
        role="menu"
        tabindex="-1"
        style:left="{accountMenu.left}px"
        style:top="{accountMenu.top}px"
        onclick={(e) => e.stopPropagation()}
      >
        {#if accountMenu.fromCard && !running[menuAccount.id] && !launch}
          <button
            type="button"
            class="pop-item"
            role="menuitem"
            onclick={() => {
              const id = menuAccount.id;
              accountMenu = null;
              void startLaunch(id);
            }}
          >
            <svg aria-hidden="true" width="15" height="15" viewBox="0 0 24 24" fill="currentColor">
              <path d="M7 4.5v15l12.5-7.5z" />
            </svg>
            <span>Играть</span>
          </button>
        {/if}

        <button
          type="button"
          class="pop-item"
          role="menuitem"
          onclick={() => openEditDialog(menuAccount)}
        >
          <svg
            aria-hidden="true"
            width="15"
            height="15"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="M16.5 4.5l3 3L8 19l-4 1 1-4L16.5 4.5z" />
          </svg>
          <span>Изменить</span>
        </button>

        <div class="ctx-sep"></div>

        <button
          type="button"
          class="pop-item danger"
          role="menuitem"
          onclick={() => {
            selectAccount(menuAccount.id);
            accountMenu = null;
            confirmDelete = true;
          }}
        >
          <svg
            aria-hidden="true"
            width="15"
            height="15"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="M5 7h14M10 11v5M14 11v5M7 7l1 12h8l1-12M9.5 7V5h5v2" />
          </svg>
          <span>Удалить</span>
        </button>
      </div>
    {/if}

    {#if cardDrag?.active && draggedAccount}
      {@const dragServer =
        draggedAccount.server !== null ? findServer(servers, draggedAccount.server) : null}
      {@const dragIsRun = !!running[draggedAccount.id]}
      <div
        class="card on drag-ghost"
        class:settling={cardDrag.settling}
        aria-hidden="true"
        style:width="{cardDrag.width}px"
        style:height="{cardDrag.height}px"
        style:transform="translate3d({cardDrag.x}px, {cardDrag.y}px, 0) scale({cardDrag.settling
          ? 1
          : 1.035})"
      >
        <span class="avatar">{initials(draggedAccount.nick)}</span>
        <span class="card-info">
          <span class="card-nick">{draggedAccount.nick}</span>
          <span class="card-srv">
            <span class="plate">{draggedAccount.server ?? 'IP'}</span>
            <span class="card-srv-name">
              {dragServer ? dragServer.name : (draggedAccount.host ?? '—')}
            </span>
          </span>
        </span>
        {#if dragIsRun}
          <span class="card-running">
            <span class="run-dot-wrap">
              <span class="run-dot"></span>
            </span>
            в игре
          </span>
        {/if}
      </div>
    {/if}

    {#if dropOverlay.active}
      <div class="drop-veil" aria-hidden="true">
        <div class="drop-frame anim-in">
          <svg
            width="24"
            height="24"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="M12 4v11m0 0l-4-4m4 4l4-4M5 18h14" />
          </svg>
          <span class="drop-title">
            {dropOverlay.count > 1
              ? `Отпусти файлы (${dropOverlay.count}) для импорта`
              : 'Отпусти .bat для импорта'}
          </span>
          <span class="drop-sub">поддерживаются .bat, .cmd и папки с ними</span>
        </div>
      </div>
    {/if}

    <div class="toast-slot" role="status" aria-live="polite">
      {#if toast}
        <button
          type="button"
          class="toast anim-in"
          class:err={toast.kind === 'err'}
          onclick={() => (toast = null)}
        >
          <span class="toast-dot"></span>
          <span>{toast.text}</span>
        </button>
      {/if}
    </div>

    {#if settingsOpen}
      <SettingsDialog
        gameDir={resolvedGameDir}
        {closeOnLaunch}
        {transparentWindow}
        ready={settingsReady}
        desktop={tauriMode}
        onChooseFolder={chooseGameDir}
        onCloseOnLaunch={updateCloseOnLaunch}
        onWindowTransparency={updateWindowTransparency}
        onImportBat={importBatFromPicker}
        onClose={() => {
          settingsOpen = false;
          settingsButton?.focus({ preventScroll: true });
        }}
      />
    {/if}

    {#if dialogState}
      <NewLaunchDialog
        mode={dialogMode}
        status={dialogState}
        {servers}
        {form}
        error={formError}
        errorCount={formErrorTick}
        onClose={closeDialog}
        onSave={() => void submitDialog(false)}
        onPlay={() => {
          void submitDialog(true).then((id) => {
            if (id) void startLaunch(id);
          });
        }}
        onUpdateForm={updateForm}
      />
    {/if}
  </div>
</div>

<style>
  .shell {
    width: 100%;
    height: 100%;
    position: relative;
    overflow: hidden;
  }

  .shell.web-fallback,
  .shell.opaque {
    background: var(--bg-base);
  }

  .win {
    width: 100%;
    height: 100%;
    position: relative;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--bg-glass);
    box-shadow: inset 0 0 0 1px rgba(239, 233, 222, 0.1);
  }

  .shell.opaque .win {
    background: var(--bg-base);
  }

  .shell.pre .win {
    opacity: 0;
  }

  .shell.boot .win {
    animation: sb-win 0.44s var(--ease) both;
  }

  .titlebar {
    position: relative;
    height: 48px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 8px 0 16px;
  }

  .fseg button {
    color: var(--text-secondary);
  }

  .fseg button.active {
    color: var(--text-primary);
  }

  .seg-count {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-muted);
  }

  .ind {
    position: absolute;
    inset: 4px;
    border-radius: 6px;
    background: #2b2926;
    clip-path: inset(0 100% 0 0 round 6px);
    transition: clip-path 0.28s var(--ease);
  }

  .spacer {
    flex: 1;
    height: 100%;
  }

  .ib:hover {
    background: rgba(239, 233, 222, 0.06);
  }

  .upd-btn {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 8px;
    border-radius: 8px;
    font-size: 12px;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .upd-dot {
    width: 6px;
    height: 6px;
    border-radius: 3px;
    transition: background-color 0.24s var(--ease);
  }

  .win-btn {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    display: grid;
    place-items: center;
  }

  .more-btn {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    display: grid;
    place-items: center;
    color: var(--text-secondary);
    background: rgba(239, 233, 222, 0.05);
    box-shadow: inset 0 0 0 1px rgba(239, 233, 222, 0.08);
    flex: none;
  }

  .more-btn:hover,
  .more-btn.open {
    color: var(--text-primary);
    background: rgba(239, 233, 222, 0.1);
  }

  .ctx-menu {
    position: fixed;
    width: 176px;
    padding: 6px;
    border-radius: 12px;
    background: var(--bg-card);
    border: 1px solid rgba(239, 233, 222, 0.14);
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.55);
    display: flex;
    flex-direction: column;
    gap: 2px;
    z-index: 35;
  }

  .ctx-sep {
    height: 1px;
    margin: 4px 6px;
    background: var(--border-subtle);
  }

  .pop-item.danger {
    color: #f08a8d;
  }

  .pop-item.danger svg {
    color: #f08a8d;
  }

  .pop-item.danger:hover {
    background: rgba(229, 72, 77, 0.14);
  }

  .pop-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 8px;
    font-size: 13px;
    color: var(--text-primary);
  }

  .pop-item:hover {
    background: var(--bg-elevated);
  }

  .pop-item svg {
    flex: none;
    color: var(--text-secondary);
  }

  .tbline {
    position: absolute;
    left: 0;
    right: 0;
    bottom: -1px;
    height: 1px;
    background: rgba(239, 233, 222, 0.5);
    transform-origin: left center;
    transition:
      transform 1.4s var(--ease),
      opacity 0.32s var(--ease);
    pointer-events: none;
  }

  .band {
    flex: none;
    height: 152px;
    padding: 16px 20px;
    display: flex;
    gap: 32px;
    border-top: 1px solid var(--border-subtle);
    border-bottom: 1px solid var(--border-subtle);
    background: rgba(239, 233, 222, 0.03);
  }

  .shell.boot .band {
    animation: sb-fade 0.4s var(--ease) 0.12s both;
  }

  .sel-col {
    width: 288px;
    flex: none;
    display: flex;
    flex-direction: column;
  }

  .sel-head {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 32px;
  }

  .sel-nick {
    flex: 1;
    min-width: 0;
    font-size: 20px;
    font-weight: 500;
    line-height: 24px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-right: 4px;
  }

  .save-temp-btn {
    height: 28px;
    padding: 0 8px;
    border-radius: 6px;
    font-size: 12px;
    box-shadow: inset 0 0 0 1px rgba(239, 233, 222, 0.12);
    flex: none;
  }

  .saved-flash {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--status-ok);
    flex: none;
  }

  .gone {
    animation: sb-out 0.2s var(--ease) both;
  }

  .sel-meta {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 16px;
    margin-top: 4px;
    font-size: 12px;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
  }

  .confirm-row {
    height: 40px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
  }

  .confirm-text {
    flex: 1;
    color: var(--text-secondary);
  }

  .del-btn {
    height: 32px;
    padding: 0 12px;
    border-radius: 8px;
    background: rgba(229, 72, 77, 0.14);
    color: #f08a8d;
    font-weight: 500;
  }

  .del-btn:hover {
    background: rgba(229, 72, 77, 0.22);
  }

  .cancel-btn {
    height: 32px;
    padding: 0 12px;
    border-radius: 8px;
    color: var(--text-secondary);
  }

  .play-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .rpc-label {
    flex: 1;
    text-align: right;
    font-size: 12px;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .shell.dragging-cards,
  .shell.dragging-cards * {
    cursor: grabbing !important;
  }

  .grid {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 16px;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
    align-content: start;
  }

  .grid::-webkit-scrollbar {
    width: 4px;
  }

  .grid::-webkit-scrollbar-thumb {
    background: rgba(239, 233, 222, 0.14);
    border-radius: 2px;
  }

  .card {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 72px;
    padding: 0 12px 0 16px;
    border-radius: 12px;
    cursor: pointer;
    background: rgba(239, 233, 222, 0.04);
    box-shadow: inset 0 0 0 1px rgba(239, 233, 222, 0.07);
    transition:
      background-color 0.15s var(--ease),
      box-shadow 0.24s var(--ease),
      opacity 0.15s var(--ease);
  }

  .card:hover {
    background: rgba(239, 233, 222, 0.07);
  }

  .card:focus-visible {
    outline: 2px solid var(--text-primary);
    outline-offset: -2px;
  }

  .card.on {
    background: rgba(38, 36, 33, 0.68);
    box-shadow:
      inset 0 0 0 1px rgba(239, 233, 222, 0.12),
      inset 0 1px 0 rgba(255, 255, 255, 0.06);
  }

  .card.drag-slot {
    background: rgba(239, 233, 222, 0.02);
    border: 1px dashed rgba(239, 233, 222, 0.22);
    box-shadow: none;
  }

  .card.drag-slot > * {
    visibility: hidden;
  }

  .drag-ghost {
    position: fixed;
    left: 0;
    top: 0;
    pointer-events: none;
    z-index: 32;
    background: #282522;
    box-shadow:
      inset 0 0 0 1px rgba(239, 233, 222, 0.2),
      inset 0 1px 0 rgba(255, 255, 255, 0.1),
      0 20px 44px rgba(0, 0, 0, 0.56);
    will-change: transform;
    transition: box-shadow 0.18s var(--ease);
  }

  .drag-ghost.settling {
    transition:
      transform 0.2s var(--ease),
      box-shadow 0.2s var(--ease);
    box-shadow:
      inset 0 0 0 1px rgba(239, 233, 222, 0.12),
      0 4px 12px rgba(0, 0, 0, 0.25);
  }

  .shell.boot .card {
    animation: sb-up 0.4s var(--ease) both;
  }

  .avatar {
    width: 32px;
    height: 32px;
    border-radius: 16px;
    background: var(--bg-elevated);
    box-shadow: inset 0 0 0 1px var(--border-subtle);
    display: grid;
    place-items: center;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);
    flex: none;
  }

  .card-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .card-nick {
    font-size: 14px;
    font-weight: 500;
    line-height: 18px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .card-srv {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    line-height: 16px;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
  }

  .card-srv-name {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .pb {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    display: grid;
    place-items: center;
    background: var(--bg-elevated);
    box-shadow: inset 0 0 0 1px var(--border-subtle);
    color: var(--text-primary);
    flex: none;
    opacity: 0.64;
  }

  .card:hover .pb,
  .card.on .pb,
  .pb:focus-visible {
    opacity: 1;
  }

  .card.on .pb {
    background: #302d29;
  }

  .pb:hover {
    background: #38342f;
  }

  .pb:active {
    transform: scale(0.97);
  }

  .card-ring {
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    flex: none;
  }

  .card-ring svg {
    transform: rotate(-90deg);
  }

  .arc {
    transition: stroke-dashoffset 0.6s var(--ease);
  }

  .card-running {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--status-ok);
    white-space: nowrap;
  }

  .run-dot-wrap {
    position: relative;
    width: 6px;
    height: 6px;
    flex: none;
  }

  .run-dot {
    position: absolute;
    inset: 0;
    border-radius: 3px;
    background: var(--status-ok);
  }

  .ping {
    position: absolute;
    inset: 0;
    border-radius: 3px;
    background: var(--status-ok);
    animation: sb-ring 1s var(--ease) 0.1s 1 both;
  }

  .empty-running {
    grid-column: span 2;
    height: 72px;
    display: flex;
    align-items: center;
    padding: 0 16px;
    font-size: 13px;
    color: var(--text-muted);
  }

  .new-card {
    color: var(--text-secondary);
    font-size: 14px;
  }

  .new-icon {
    width: 32px;
    height: 32px;
    border-radius: 16px;
    box-shadow: inset 0 0 0 1px rgba(239, 233, 222, 0.16);
    display: grid;
    place-items: center;
    flex: none;
  }

  .new-copy {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .new-title {
    line-height: 18px;
  }

  .new-sub {
    font-size: 12px;
    line-height: 16px;
    color: var(--text-muted);
  }

  .drop-veil {
    position: absolute;
    inset: 0;
    padding: 16px;
    background: rgba(12, 11, 10, 0.72);
    backdrop-filter: blur(8px);
    display: grid;
    place-items: stretch;
    z-index: 25;
    pointer-events: none;
    animation: sb-fade 0.16s var(--ease) both;
  }

  .drop-frame {
    border-radius: 14px;
    border: 1.5px dashed rgba(239, 233, 222, 0.32);
    background: rgba(28, 26, 24, 0.56);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--text-primary);
  }

  .drop-title {
    font-size: 16px;
    font-weight: 500;
  }

  .drop-sub {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .toast-slot {
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 12px;
    pointer-events: none;
    z-index: 18;
  }

  .toast {
    width: 100%;
    pointer-events: auto;
    padding: 10px 14px;
    border-radius: 10px;
    background: var(--bg-card);
    border: 1px solid rgba(76, 195, 138, 0.35);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45);
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--text-primary);
  }

  .toast.err {
    border-color: rgba(229, 72, 77, 0.45);
  }

  .toast-dot {
    width: 6px;
    height: 6px;
    border-radius: 3px;
    background: var(--status-ok);
    flex: none;
  }

  .toast.err .toast-dot {
    background: var(--status-err);
  }

  .swap-a {
    animation: sb-up 0.28s var(--ease) both;
  }

  .swap-b {
    animation: sb-up2 0.28s var(--ease) both;
  }

  @media (prefers-reduced-motion: reduce) {
    .shell.pre .win {
      opacity: 1;
    }
  }
</style>
