import type {
  CatalogSnapshot,
  RoiDiagnosticResult,
  SessionCommand,
  SessionProjection,
} from '../types/session';
import { createBrowserFallback } from './browserFallback';

interface TauriWindow extends Window {
  __TAURI_INTERNALS__?: {
    invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
  };
  __TAURI__?: {
    core?: {
      invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
    };
    event?: {
      listen: <T>(
        event: string,
        handler: (payload: { payload: T }) => void,
      ) => Promise<() => void>;
    };
  };
}

export function isTauriRuntime(): boolean {
  if (typeof window === 'undefined') return false;
  const w = window as TauriWindow;
  return Boolean(w.__TAURI_INTERNALS__ || w.__TAURI__);
}

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const w = window as TauriWindow;
  const invoke = w.__TAURI__?.core?.invoke ?? w.__TAURI_INTERNALS__?.invoke;
  if (!invoke) {
    throw new Error(`Tauri invoke unavailable for command: ${cmd}`);
  }
  return invoke<T>(cmd, args);
}

export interface SessionClient {
  getSession: () => Promise<SessionProjection>;
  getCatalog: () => Promise<CatalogSnapshot>;
  dispatch: (command: SessionCommand) => Promise<SessionProjection>;
  exportRoiDiagnostic: () => Promise<RoiDiagnosticResult>;
  subscribe: (onUpdate: (projection: SessionProjection) => void) => () => void;
  dispose: () => void;
}

export function createSessionClient(): SessionClient {
  if (isTauriRuntime()) {
    let disposed = false;
    const unlisteners = new Set<() => void>();

    const subscribe = (onUpdate: (projection: SessionProjection) => void) => {
      let localDisposed = false;
      let localUnlisten: (() => void) | null = null;
      const listen = (window as TauriWindow).__TAURI__?.event?.listen;

      if (listen) {
        void listen<SessionProjection>('session:updated', (ev) => {
          if (!disposed && !localDisposed) {
            onUpdate(ev.payload);
          }
        })
          .then((unlisten) => {
            if (disposed || localDisposed) {
              unlisten();
            } else {
              localUnlisten = unlisten;
              unlisteners.add(unlisten);
            }
          })
          .catch(() => {});
      }

      return () => {
        localDisposed = true;
        if (localUnlisten) {
          unlisteners.delete(localUnlisten);
          localUnlisten();
          localUnlisten = null;
        }
      };
    };

    const dispose = () => {
      disposed = true;
      for (const fn of unlisteners) {
        fn();
      }
      unlisteners.clear();
    };

    return {
      getSession: () => tauriInvoke<SessionProjection>('cmd_get_session'),
      getCatalog: () => tauriInvoke<CatalogSnapshot>('cmd_get_catalog'),
      dispatch: (command) => tauriInvoke<SessionProjection>('cmd_dispatch_session', { command }),
      exportRoiDiagnostic: () => tauriInvoke<RoiDiagnosticResult>('cmd_export_roi_diagnostic'),
      subscribe,
      dispose,
    };
  }

  // Browser preview fallback + Ctrl+Alt zero-conflict shortcuts
  const fallback = createBrowserFallback();
  let keyListener: ((e: KeyboardEvent) => void) | null = null;

  if (typeof window !== 'undefined') {
    const isEditableElement = (el: EventTarget | Element | null | undefined): boolean => {
      if (!el || typeof el !== 'object') return false;
      const htmlEl = el as HTMLElement;
      const tag = htmlEl.tagName;
      return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || Boolean(htmlEl.isContentEditable);
    };

    keyListener = (e: KeyboardEvent) => {
      if (e.isComposing || e.keyCode === 229) return;
      if (!e.ctrlKey || !e.altKey || e.shiftKey || e.metaKey) return;
      if (
        isEditableElement(e.target) ||
        (typeof document !== 'undefined' && isEditableElement(document.activeElement))
      ) {
        return;
      }

      const code = e.code;
      const key = e.key ? e.key.toLowerCase() : '';

      if (code === 'Digit1' || code === 'Digit2' || code === 'Digit3' || code === 'Digit4') {
        e.preventDefault();
        const idx = Number(code.slice(5)) - 1;
        const offered = fallback.getSession().state.offeredAugments[idx];
        if (offered) fallback.dispatch({ type: 'lock_augment', augmentId: offered });
      } else if (code === 'KeyH') {
        e.preventDefault();
        fallback.dispatch({ type: 'toggle_hud' });
      } else if (code === 'KeyT') {
        e.preventDefault();
        fallback.dispatch({ type: 'toggle_drawer' });
      } else if (code === 'KeyX') {
        e.preventDefault();
        fallback.dispatch({ type: 'cycle_track' });
      } else if (code === 'KeyC') {
        e.preventDefault();
        fallback.dispatch({ type: 'set_overlay_interactive' });
      } else if (code === 'KeyO') {
        e.preventDefault();
        fallback.dispatch({ type: 'trigger_rescan' });
      } else if (!code) {
        if (key >= '1' && key <= '4') {
          e.preventDefault();
          const idx = Number(key) - 1;
          const offered = fallback.getSession().state.offeredAugments[idx];
          if (offered) fallback.dispatch({ type: 'lock_augment', augmentId: offered });
        } else if (key === 'h') {
          e.preventDefault();
          fallback.dispatch({ type: 'toggle_hud' });
        } else if (key === 't') {
          e.preventDefault();
          fallback.dispatch({ type: 'toggle_drawer' });
        } else if (key === 'x') {
          e.preventDefault();
          fallback.dispatch({ type: 'cycle_track' });
        } else if (key === 'c') {
          e.preventDefault();
          fallback.dispatch({ type: 'set_overlay_interactive' });
        } else if (key === 'o') {
          e.preventDefault();
          fallback.dispatch({ type: 'trigger_rescan' });
        }
      }
    };
    window.addEventListener('keydown', keyListener);
  }

  return {
    getSession: async () => fallback.getSession(),
    getCatalog: async () => fallback.getCatalog(),
    dispatch: async (command) => fallback.dispatch(command),
    exportRoiDiagnostic: async () => {
      throw new Error('浏览器预览模式无法访问本机文件系统，请在 Tauri 桌面端点击导出 ROI 校准图');
    },
    subscribe: (onUpdate) => fallback.subscribe(onUpdate),
    dispose: () => {
      if (keyListener && typeof window !== 'undefined') {
        window.removeEventListener('keydown', keyListener);
        keyListener = null;
      }
      fallback.dispose();
    },
  };
}
