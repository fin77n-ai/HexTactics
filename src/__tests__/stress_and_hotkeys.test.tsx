import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createBrowserFallback } from '../bridge/browserFallback';
import { createSessionClient } from '../bridge/sessionClient';
import { handleConsoleKeyDown } from '../components/ConsoleWorkspace';

interface MockKeyEvent {
  key: string;
  code: string;
  altKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
  isComposing: boolean;
  keyCode: number;
  target: unknown;
  preventDefault: () => void;
}

type MockKeyEventInput = Pick<MockKeyEvent, 'key' | 'code'> &
  Partial<Omit<MockKeyEvent, 'key' | 'code' | 'preventDefault'>>;

function makeKeyEvent(partial: MockKeyEventInput): MockKeyEvent {
  return {
    altKey: false,
    ctrlKey: false,
    shiftKey: false,
    metaKey: false,
    isComposing: false,
    keyCode: 0,
    target: null,
    ...partial,
    preventDefault: vi.fn(),
  };
}

function createWindowStub() {
  const listeners = new Map<string, Set<(e: unknown) => void>>();
  return {
    addEventListener(type: string, fn: (e: unknown) => void) {
      let set = listeners.get(type);
      if (!set) {
        set = new Set();
        listeners.set(type, set);
      }
      set.add(fn);
    },
    removeEventListener(type: string, fn: (e: unknown) => void) {
      listeners.get(type)?.delete(fn);
    },
    dispatchKeyDown(ev: MockKeyEvent) {
      for (const fn of listeners.get('keydown') ?? []) {
        fn(ev);
      }
    },
  };
}

describe('Zero-Conflict Hotkeys, Chinese IME Guard & Stress Soak', () => {
  const originalWindow = globalThis.window;
  const originalDocument = globalThis.document;
  let winStub: ReturnType<typeof createWindowStub>;

  beforeEach(() => {
    winStub = createWindowStub();
    (globalThis as unknown as Record<string, unknown>).window = winStub;
    (globalThis as unknown as Record<string, unknown>).document = { activeElement: null };
  });

  afterEach(() => {
    (globalThis as unknown as Record<string, unknown>).window = originalWindow;
    (globalThis as unknown as Record<string, unknown>).document = originalDocument;
  });

  it('Test A (LoL Keybind Non-Interference): Alt+E/R/Q/W/D/F/1..4/C and Ctrl+E/R cause ZERO mutations', async () => {
    const client = createSessionClient();
    const before = await client.getSession();
    const updates = vi.fn();
    const unsub = client.subscribe(updates);

    const lolChords: MockKeyEventInput[] = [
      { key: 'e', code: 'KeyE', altKey: true },
      { key: 'r', code: 'KeyR', altKey: true },
      { key: 'q', code: 'KeyQ', altKey: true },
      { key: 'w', code: 'KeyW', altKey: true },
      { key: 'd', code: 'KeyD', altKey: true },
      { key: 'f', code: 'KeyF', altKey: true },
      { key: '1', code: 'Digit1', altKey: true },
      { key: '2', code: 'Digit2', altKey: true },
      { key: '3', code: 'Digit3', altKey: true },
      { key: '4', code: 'Digit4', altKey: true },
      { key: 'c', code: 'KeyC', altKey: true },
      { key: 'e', code: 'KeyE', ctrlKey: true },
      { key: 'r', code: 'KeyR', ctrlKey: true },
    ];

    for (const chord of lolChords) {
      const ev = makeKeyEvent(chord);
      winStub.dispatchKeyDown(ev);
      expect(ev.preventDefault).not.toHaveBeenCalled();
    }

    const after = await client.getSession();
    expect(updates).not.toHaveBeenCalled();
    expect(after.state).toEqual(before.state);
    expect(after.ui).toEqual(before.ui);

    unsub();
    client.dispose();
  });

  it('Test B (Chinese IME & Input Guard): composing Escape/1/r and typing 1/r// inside <input> never wipe or fire actions', () => {
    const onClearQueries = vi.fn();
    const onFocusHeroSearch = vi.fn();
    const onLockAugment = vi.fn();
    const onDealRandom = vi.fn();

    const inputEl = { tagName: 'INPUT', isContentEditable: false, blur: vi.fn() } as unknown as HTMLElement;
    const editableEl = { tagName: 'DIV', isContentEditable: true, blur: vi.fn() } as unknown as HTMLElement;

    const ctx = {
      activeElement: inputEl,
      offeredAugments: ['1029', '1225', '1045'],
      onClearQueries,
      onFocusHeroSearch,
      onLockAugment,
      onDealRandom,
    };

    // Composing IME events (isComposing: true or keyCode: 229) must be ignored completely
    for (const ev of [
      makeKeyEvent({ key: 'Escape', code: 'Escape', isComposing: true }),
      makeKeyEvent({ key: '1', code: 'Digit1', isComposing: true }),
      makeKeyEvent({ key: 'r', code: 'KeyR', isComposing: true }),
      makeKeyEvent({ key: 'Escape', code: 'Escape', keyCode: 229 }),
    ]) {
      expect(handleConsoleKeyDown(ev, ctx)).toBe(false);
    }

    // Non-composing typing inside <input> must not pick cards, reroll, or steal `/`
    for (const ev of [
      makeKeyEvent({ key: '1', code: 'Digit1' }),
      makeKeyEvent({ key: 'r', code: 'KeyR' }),
      makeKeyEvent({ key: '/', code: 'Slash' }),
    ]) {
      expect(handleConsoleKeyDown(ev, ctx)).toBe(false);
    }

    // contentEditable element must also be guarded
    expect(
      handleConsoleKeyDown(makeKeyEvent({ key: '1', code: 'Digit1' }), {
        ...ctx,
        activeElement: editableEl,
      }),
    ).toBe(false);

    expect(onClearQueries).not.toHaveBeenCalled();
    expect(onFocusHeroSearch).not.toHaveBeenCalled();
    expect(onLockAugment).not.toHaveBeenCalled();
    expect(onDealRandom).not.toHaveBeenCalled();
    expect(inputEl.blur).not.toHaveBeenCalled();

    // Also verify sessionClient ignores Ctrl+Alt chords while typing in <input> or composing
    const client = createSessionClient();
    const updates = vi.fn();
    const unsub = client.subscribe(updates);
    (globalThis as unknown as Record<string, unknown>).document = { activeElement: inputEl };

    winStub.dispatchKeyDown(makeKeyEvent({ key: 't', code: 'KeyT', ctrlKey: true, altKey: true }));
    winStub.dispatchKeyDown(
      makeKeyEvent({ key: 'h', code: 'KeyH', ctrlKey: true, altKey: true, isComposing: true }),
    );
    expect(updates).not.toHaveBeenCalled();

    unsub();
    client.dispose();
  });

  it('Test C (New Ctrl+Alt Chords): Ctrl+Alt+T/H/C/X/O/1 fire exact expected actions', async () => {
    const client = createSessionClient();
    const initial = await client.getSession();
    expect(initial.ui.showDrawer).toBe(true);
    expect(initial.ui.showHud).toBe(true);
    expect(initial.ui.overlayInteractive).toBe(true);
    expect(initial.state.selectedTrackId).toBeNull();
    expect(initial.state.offeredAugments).toEqual(['1029', '1225', '1045']);

    // Ctrl+Alt+T -> toggle_drawer
    const evT = makeKeyEvent({ key: '†', code: 'KeyT', ctrlKey: true, altKey: true });
    winStub.dispatchKeyDown(evT);
    expect(evT.preventDefault).toHaveBeenCalledTimes(1);
    expect((await client.getSession()).ui.showDrawer).toBe(false);

    // Ctrl+Alt+H -> toggle_hud
    const evH = makeKeyEvent({ key: '˙', code: 'KeyH', ctrlKey: true, altKey: true });
    winStub.dispatchKeyDown(evH);
    expect(evH.preventDefault).toHaveBeenCalledTimes(1);
    expect((await client.getSession()).ui.showHud).toBe(false);

    // Ctrl+Alt+C -> set_overlay_interactive (true -> false)
    const evC = makeKeyEvent({ key: 'ç', code: 'KeyC', ctrlKey: true, altKey: true });
    winStub.dispatchKeyDown(evC);
    expect(evC.preventDefault).toHaveBeenCalledTimes(1);
    expect((await client.getSession()).ui.overlayInteractive).toBe(false);

    // Ctrl+Alt+X -> cycle_track
    const evX = makeKeyEvent({ key: '≈', code: 'KeyX', ctrlKey: true, altKey: true });
    winStub.dispatchKeyDown(evX);
    expect(evX.preventDefault).toHaveBeenCalledTimes(1);
    expect((await client.getSession()).state.selectedTrackId).not.toBeNull();

    // Ctrl+Alt+O -> trigger_rescan
    const evO = makeKeyEvent({ key: 'ø', code: 'KeyO', ctrlKey: true, altKey: true });
    winStub.dispatchKeyDown(evO);
    expect(evO.preventDefault).toHaveBeenCalledTimes(1);
    expect((await client.getSession()).ui.coachTip).toContain('手动重扫');

    // Ctrl+Alt+1 -> lock_augment (slot 0 = '1029')
    const ev1 = makeKeyEvent({ key: '¡', code: 'Digit1', ctrlKey: true, altKey: true });
    winStub.dispatchKeyDown(ev1);
    expect(ev1.preventDefault).toHaveBeenCalledTimes(1);
    const afterLock = await client.getSession();
    expect(afterLock.state.ownedAugments.map((a) => a.id)).toContain('1029');
    expect(afterLock.state.offeredAugments).toEqual([]);

    client.dispose();
  });

  it('Test D (High-Frequency Stress & Mount/Unmount Leak Soak): 1,000 mutations + 200 dispose cycles < 2,000ms with 0 errors', async () => {
    const start = performance.now();

    const fb = createBrowserFallback();
    const unsubMain = fb.subscribe(() => {});

    for (let i = 0; i < 1000; i++) {
      if (i % 4 === 0) {
        fb.dispatch({ type: 'toggle_hud' });
      } else if (i % 4 === 1) {
        fb.dispatch({ type: 'toggle_drawer' });
      } else if (i % 4 === 2) {
        fb.dispatch({ type: 'cycle_track' });
      } else {
        fb.dispatch({ type: 'set_overlay_interactive' });
      }
    }
    unsubMain();
    fb.dispose();

    // Dispatching after dispose() must NOT throw "Channel is closed"
    expect(() => fb.dispatch({ type: 'toggle_hud' })).not.toThrow();

    // 200 rapid subscribe/unsubscribe/dispose cycles on sessionClient
    for (let i = 0; i < 200; i++) {
      const client = createSessionClient();
      const unsub = client.subscribe(() => {});
      await client.dispatch({ type: 'toggle_hud' });
      unsub();
      client.dispose();
    }

    const elapsedMs = performance.now() - start;
    expect(elapsedMs).toBeLessThan(2000);
  });
});
