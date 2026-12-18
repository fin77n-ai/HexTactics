import type { BoardSnapshot } from '../types/domain';

export interface SensorBridgeHandlers {
  onCardOffer?: (offeredIds: string[], nowMs: number) => void;
  onOfferDismissed?: () => void;
  onCardAutoPicked?: (augmentId: string) => void;
  onGameSnapshot?: (snapshot: Partial<BoardSnapshot>) => void;
  onHotkeyLockCard?: (slotIndex: number) => void;
  onLockAugmentId?: (augmentId: string) => void;
  onResetMatch?: (heroId?: string) => void;
  onHotkeyToggleHud?: () => void;
  onHotkeyToggleDrawer?: () => void;
  onHotkeyCycleTrack?: () => void;
  onByokAdvice?: (advice: string) => void;
}

export interface SensorBridge {
  mode: 'tauri' | 'browser-sandbox';
  dispose: () => void;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: {
      invoke?: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
    };
    __TAURI__?: {
      core?: {
        invoke?: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
      };
      event?: {
        listen: <T>(
          event: string,
          handler: (event: { payload: T }) => void,
        ) => Promise<() => void>;
      };
    };
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__);
}

export function invokeTauriCommand(
  cmd: string,
  args?: Record<string, unknown>,
): Promise<unknown> | undefined {
  if (!isTauriRuntime()) return undefined;
  const fn = window.__TAURI__?.core?.invoke ?? window.__TAURI_INTERNALS__?.invoke;
  return fn ? fn(cmd, args) : undefined;
}

export function createSensorBridge(handlers: SensorBridgeHandlers): SensorBridge {
  if (isTauriRuntime() && window.__TAURI__?.event?.listen) {
    const unlisteners: Array<() => void> = [];
    const listen = window.__TAURI__.event.listen;

    void listen<{ offeredIds: string[]; timestampMs?: number }>('vision:card_offer', (e) => {
      handlers.onCardOffer?.(e.payload.offeredIds, e.payload.timestampMs ?? Date.now());
    }).then((u) => unlisteners.push(u));

    void listen<void>('vision:offer_dismissed', () => {
      handlers.onOfferDismissed?.();
    }).then((u) => unlisteners.push(u));

    void listen<{ augmentId: string }>('vision:card_auto_picked', (e) => {
      handlers.onCardAutoPicked?.(e.payload.augmentId);
    }).then((u) => unlisteners.push(u));

    void listen<Partial<BoardSnapshot>>('live:game_snapshot', (e) => {
      handlers.onGameSnapshot?.(e.payload);
    }).then((u) => unlisteners.push(u));

    void listen<{ slotIndex: number }>('hotkey:lock_card', (e) => {
      handlers.onHotkeyLockCard?.(e.payload.slotIndex);
    }).then((u) => unlisteners.push(u));

    void listen<{ augmentId: string }>('session:lock_augment', (e) => {
      handlers.onLockAugmentId?.(e.payload.augmentId);
    }).then((u) => unlisteners.push(u));

    void listen<{ heroId?: string }>('session:reset_match', (e) => {
      handlers.onResetMatch?.(e.payload?.heroId);
    }).then((u) => unlisteners.push(u));

    void listen<void>('hotkey:toggle_hud', () => {
      handlers.onHotkeyToggleHud?.();
    }).then((u) => unlisteners.push(u));

    void listen<void>('hotkey:toggle_drawer', () => {
      handlers.onHotkeyToggleDrawer?.();
    }).then((u) => unlisteners.push(u));

    void listen<void>('hotkey:cycle_track', () => {
      handlers.onHotkeyCycleTrack?.();
    }).then((u) => unlisteners.push(u));

    void listen<{ text: string }>('byok:advice', (e) => {
      handlers.onByokAdvice?.(e.payload.text);
    }).then((u) => unlisteners.push(u));

    return {
      mode: 'tauri',
      dispose: () => {
        for (const u of unlisteners) u();
      },
    };
  }

  // Browser Sandbox Bridge: bind Alt+1..4, Alt+H, Alt+E keyboard shortcuts locally
  const onKeyDown = (e: KeyboardEvent) => {
    if (!e.altKey) return;
    if (e.key >= '1' && e.key <= '4') {
      e.preventDefault();
      handlers.onHotkeyLockCard?.(Number(e.key) - 1);
    } else if (e.key.toLowerCase() === 'h') {
      e.preventDefault();
      handlers.onHotkeyToggleHud?.();
    } else if (e.key.toLowerCase() === 'e') {
      e.preventDefault();
      handlers.onHotkeyToggleDrawer?.();
    } else if (e.key.toLowerCase() === 'x') {
      e.preventDefault();
      handlers.onHotkeyCycleTrack?.();
    }
  };

  if (typeof window !== 'undefined') {
    window.addEventListener('keydown', onKeyDown);
  }

  return {
    mode: 'browser-sandbox',
    dispose: () => {
      if (typeof window !== 'undefined') {
        window.removeEventListener('keydown', onKeyDown);
      }
    },
  };
}
