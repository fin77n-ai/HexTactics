import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { createSessionClient, type SessionClient } from './bridge/sessionClient';
import { CardsHud } from './components/CardsHud';
import { ConsoleWorkspace } from './components/ConsoleWorkspace';
import { TacticsDrawer } from './components/TacticsDrawer';
import type { CatalogSnapshot, SessionCommand, SessionProjection } from './types/session';

export function App() {
  const clientRef = useRef<SessionClient | null>(null);
  const [projection, setProjection] = useState<SessionProjection | null>(null);
  const [catalog, setCatalog] = useState<CatalogSnapshot | null>(null);
  const [error, setError] = useState<string | null>(null);

  const windowMode = useMemo(() => {
    const params = new URLSearchParams(window.location.search);
    return params.get('window') ?? 'workbench';
  }, []);

  useEffect(() => {
    const client = createSessionClient();
    clientRef.current = client;
    let active = true;

    const unsubscribe = client.subscribe((next) => {
      if (active) setProjection(next);
    });

    Promise.all([client.getSession(), client.getCatalog()])
      .then(([session, cat]) => {
        if (!active) return;
        setProjection(session);
        setCatalog(cat);
      })
      .catch((err) => {
        if (active) setError(err instanceof Error ? err.message : String(err));
      });

    return () => {
      active = false;
      unsubscribe();
      client.dispose();
      clientRef.current = null;
    };
  }, []);

  const dispatch = useCallback((command: SessionCommand) => {
    const client = clientRef.current;
    if (!client) return;
    void client
      .dispatch(command)
      .then((next) => setProjection(next))
      .catch((err) => setError(err instanceof Error ? err.message : String(err)));
  }, []);

  if (error) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-[#050A14] p-6 text-sm text-rose-400">
        会话连接异常：{error}
      </div>
    );
  }

  if (!projection || !catalog) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-[#050A14] text-sm text-[#C89B3C]">
        正在同步 HexTactics 战术会话...
      </div>
    );
  }

  if (windowMode === 'cards-hud') {
    if (!projection.ui.showHud) return null;
    return (
      <CardsHud
        plan={projection.plan}
        overlayInteractive={projection.ui.overlayInteractive}
        onLockCard={(augmentId) => dispatch({ type: 'lock_augment', augmentId })}
        onToggleInteractive={() => dispatch({ type: 'set_overlay_interactive' })}
        compactOverlay
      />
    );
  }

  if (windowMode === 'tactics-drawer') {
    return (
      <div className="w-[356px] bg-transparent p-0.5">
        <TacticsDrawer
          projection={projection}
          catalog={catalog}
          collapsed={!projection.ui.showDrawer}
          onToggleCollapse={() => dispatch({ type: 'toggle_drawer' })}
          onSelectHero={(heroId) => dispatch({ type: 'select_hero', heroId })}
          onSetBand={(band) => dispatch({ type: 'set_band', band })}
          onSelectTrack={(trackId) => dispatch({ type: 'select_track', trackId })}
          onLockAugment={(augmentId) => dispatch({ type: 'lock_augment', augmentId })}
          onRemoveAugment={(augmentId) => dispatch({ type: 'remove_augment', augmentId })}
          onToggleInteractive={() => dispatch({ type: 'set_overlay_interactive' })}
          compactOverlay
        />
      </div>
    );
  }

  return (
    <ConsoleWorkspace
      projection={projection}
      catalog={catalog}
      onDispatch={dispatch}
      onExportRoiDiagnostic={() => {
        const client = clientRef.current;
        if (!client) return Promise.reject(new Error('会话客户端未就绪'));
        return client.exportRoiDiagnostic();
      }}
    />
  );
}

export default App;
