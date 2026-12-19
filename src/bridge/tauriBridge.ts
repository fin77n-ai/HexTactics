interface TauriWindow extends Window {
  __TAURI_INTERNALS__?: {
    invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
  };
  __TAURI__?: {
    core?: {
      invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
    };
  };
}

function getTauriInvoke():
  | (<T>(cmd: string, args?: Record<string, unknown>) => Promise<T>)
  | null {
  if (typeof window === 'undefined') return null;
  const w = window as TauriWindow;
  return w.__TAURI__?.core?.invoke ?? w.__TAURI_INTERNALS__?.invoke ?? null;
}

const lcuIconCache = new Map<string, string | null>();
const pendingIds = new Set<string>();
const pendingWaiters: Array<{
  ids: string[];
  resolve: (result: Record<string, string>) => void;
}> = [];
let flushTimer: ReturnType<typeof setTimeout> | null = null;

function collectFromCache(ids: string[]): Record<string, string> {
  const out: Record<string, string> = {};
  for (const id of ids) {
    const val = lcuIconCache.get(id);
    if (typeof val === 'string' && val.length > 0) {
      out[id] = val;
    }
  }
  return out;
}

async function flushLcuItemIcons(): Promise<void> {
  flushTimer = null;
  const batchIds = Array.from(pendingIds);
  pendingIds.clear();
  const waiters = pendingWaiters.splice(0, pendingWaiters.length);

  const invoke = getTauriInvoke();
  if (invoke && batchIds.length > 0) {
    try {
      const fetched = await invoke<Record<string, string>>('cmd_get_lcu_item_icons', {
        itemIds: batchIds,
      });
      for (const id of batchIds) {
        const url = fetched?.[id];
        lcuIconCache.set(id, typeof url === 'string' && url.length > 0 ? url : null);
      }
    } catch {
      for (const id of batchIds) {
        if (!lcuIconCache.has(id)) {
          lcuIconCache.set(id, null);
        }
      }
    }
  } else {
    for (const id of batchIds) {
      if (!lcuIconCache.has(id)) {
        lcuIconCache.set(id, null);
      }
    }
  }

  for (const waiter of waiters) {
    waiter.resolve(collectFromCache(waiter.ids));
  }
}

/**
 * Requests LCU native item icon data URLs via Tauri command `cmd_get_lcu_item_icons`.
 * Uses a module-level memory cache and a 25ms micro-batching queue so concurrent
 * `<ItemIcon />` mounts coalesce into a single IPC call.
 */
export function requestLcuItemIcons(itemIds: string[]): Promise<Record<string, string>> {
  const cleaned = Array.from(
    new Set(itemIds.map((id) => id.trim()).filter((id) => id.length > 0)),
  );
  if (cleaned.length === 0) {
    return Promise.resolve({});
  }

  const invoke = getTauriInvoke();
  if (!invoke) {
    return Promise.resolve({});
  }

  const uncached = cleaned.filter((id) => !lcuIconCache.has(id));
  if (uncached.length === 0) {
    return Promise.resolve(collectFromCache(cleaned));
  }

  for (const id of uncached) {
    pendingIds.add(id);
  }

  return new Promise<Record<string, string>>((resolve) => {
    pendingWaiters.push({ ids: cleaned, resolve });
    if (flushTimer === null) {
      flushTimer = setTimeout(() => {
        void flushLcuItemIcons();
      }, 25);
    }
  });
}

export function clearLcuItemIconCache(): void {
  lcuIconCache.clear();
  pendingIds.clear();
  pendingWaiters.length = 0;
  if (flushTimer !== null) {
    clearTimeout(flushTimer);
    flushTimer = null;
  }
}
