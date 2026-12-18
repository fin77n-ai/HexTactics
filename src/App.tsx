import { useCallback, useEffect, useMemo, useState } from 'react';
import { createSensorBridge, invokeTauriCommand, isTauriRuntime } from './bridge/sensorBridge';
import { BattlegroundsWorkbench } from './components/BattlegroundsWorkbench';
import { CardsHud } from './components/CardsHud';
import { TacticsDrawer } from './components/TacticsDrawer';
import { loadStatsDb } from './data/statsLoader';
import { autoLockAugment, evaluateTactics, lockAugment, processCardOffer } from './engine/tacticsEngine';
import type { MatchState, StatsDb } from './types/domain';

function createInitialState(): MatchState {
  return {
    heroId: '96', // 克格莫 大嘴
    band: 'all',
    stage: 1,
    ownedAugments: [],
    offeredAugments: ['1029', '1045', '1225'],
    lastOfferMs: Date.now(),
    rerollCountInStage: 0,
    board: {
      heroId: '96',
      isDead: false,
      currentGold: 1800,
      gameTimeSeconds: 260,
      ownedItemIds: ['1043'],
      allyHasAntiHeal: true,
      enemies: [],
    },
  };
}

export function App() {
  const [db, setDb] = useState<StatsDb | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [state, setState] = useState<MatchState>(createInitialState);
  const [showHud, setShowHud] = useState(true);
  const [showDrawer, setShowDrawer] = useState(true);
  const [byokAdvice, setByokAdvice] = useState<string | null>(null);

  const windowMode = useMemo(() => {
    const params = new URLSearchParams(window.location.search);
    return params.get('window') ?? 'workbench';
  }, []);

  useEffect(() => {
    loadStatsDb('.')
      .then(setDb)
      .catch((err) => setError(err instanceof Error ? err.message : String(err)));
  }, []);

  const handleSelectHero = useCallback((heroId: string) => {
    setState((prev) => ({
      ...prev,
      heroId,
      board: { ...prev.board, heroId },
    }));
    if (isTauriRuntime()) {
      void invokeTauriCommand('cmd_select_hero', { heroId });
    }
  }, []);

  const handleSelectTrack = useCallback((trackId: string | null) => {
    setState((prev) => ({
      ...prev,
      selectedTrackId: trackId,
    }));
  }, []);

  const handleCycleTrack = useCallback(() => {
    if (!db) return;
    setState((prev) => {
      const curPlan = evaluateTactics(prev, db);
      const ids: Array<string | null> = [
        null,
        ...curPlan.recommendedTracks.map((t) => t.id),
      ];
      const curIdx = ids.indexOf(prev.selectedTrackId ?? null);
      const nextId = ids[(curIdx + 1) % ids.length] ?? null;
      return {
        ...prev,
        selectedTrackId: nextId,
      };
    });
  }, [db]);

  const handleLockCard = useCallback((augId: string) => {
    setState((prev) => lockAugment(prev, augId));
    if (isTauriRuntime()) {
      void invokeTauriCommand('cmd_lock_augment', { augmentId: augId });
    }
  }, []);

  const handleSimulateOffer = useCallback((offeredIds: string[], nowMs: number) => {
    setState((prev) => processCardOffer(prev, offeredIds, nowMs));
  }, []);

  useEffect(() => {
    const bridge = createSensorBridge({
      onCardOffer: (ids, nowMs) => handleSimulateOffer(ids, nowMs),
      onOfferDismissed: () =>
        setState((prev) => ({
          ...prev,
          offeredAugments: [],
        })),
      onCardAutoPicked: (augId) =>
        setState((prev) => autoLockAugment(prev, augId)),
      onGameSnapshot: (patch) =>
        setState((prev) => ({
          ...prev,
          heroId: patch.heroId ?? prev.heroId,
          board: { ...prev.board, ...patch },
        })),
      onHotkeyLockCard: (slotIdx) => {
        setState((prev) => {
          const id = prev.offeredAugments[slotIdx];
          return id ? lockAugment(prev, id) : prev;
        });
      },
      onLockAugmentId: (augId) => {
        setState((prev) => lockAugment(prev, augId));
      },
      onResetMatch: (heroId) => {
        setState(() => {
          const base = createInitialState();
          const nextHero = heroId ?? base.heroId;
          return {
            ...base,
            heroId: nextHero,
            offeredAugments: [],
            ownedAugments: [],
            lastOfferMs: null,
            board: { ...base.board, heroId: nextHero },
          };
        });
      },
      onHotkeyToggleHud: () => setShowHud((v) => !v),
      onHotkeyToggleDrawer: () => setShowDrawer((v) => !v),
      onHotkeyCycleTrack: () => handleCycleTrack(),
      onByokAdvice: (text) => setByokAdvice(text),
    });
    return () => bridge.dispose();
  }, [handleSimulateOffer, handleCycleTrack]);

  const plan = useMemo(() => {
    if (!db) return null;
    return evaluateTactics(state, db);
  }, [db, state]);

  const handleApplyPreset = useCallback((presetId: string) => {
    const now = Date.now();
    if (presetId === 'kogmaw_ethereal') {
      setState({
        ...createInitialState(),
        heroId: '96',
        ownedAugments: ['1029'],
        offeredAugments: ['1225', '1045', '1058'],
        stage: 2,
        lastOfferMs: now,
      });
    } else if (presetId === 'corki_anti_trap') {
      setState({
        ...createInitialState(),
        heroId: '42',
        ownedAugments: ['1004'],
        offeredAugments: ['1349', '1088', '1058'],
        stage: 2,
        lastOfferMs: now,
      });
    } else if (presetId === 'brand_infernal') {
      setState({
        ...createInitialState(),
        heroId: '63',
        ownedAugments: ['1045'],
        offeredAugments: ['3086', '1029', '1068'],
        stage: 2,
        lastOfferMs: now,
      });
    } else if (presetId === 'enemy_heartsteel') {
      setState((prev) => ({
        ...prev,
        board: {
          ...prev.board,
          isDead: true,
          currentGold: 1650,
          allyHasAntiHeal: false,
          enemies: [
            { championName: 'Aatrox', kills: 8, items: ['3084'] },
            { championName: 'DrMundo', kills: 5, items: ['3084'] },
          ],
        },
      }));
    } else if (presetId === 'grayscreen_1800g') {
      setState({
        ...createInitialState(),
        heroId: '96',
        ownedAugments: ['1029'],
        offeredAugments: [],
        stage: 3,
        board: {
          heroId: '96',
          isDead: true,
          currentGold: 1800,
          gameTimeSeconds: 420,
          ownedItemIds: ['1043'],
          allyHasAntiHeal: true,
          enemies: [],
        },
      });
    }
  }, []);

  if (error) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-[#050A14] p-6 text-red-400">
        数据加载失败：{error}
      </div>
    );
  }

  if (!db || !plan) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-[#050A14] text-sm text-[#C89B3C]">
        正在加载 1566 万场国服海斗数据与 26 条战棋流派轨道...
      </div>
    );
  }

  // Tauri Window 1: Pure transparent 48px CardsHud bar
  if (windowMode === 'cards-hud') {
    return showHud ? <CardsHud plan={plan} onLockCard={handleLockCard} compactOverlay /> : null;
  }

  // Tauri Window 2: Pure transparent 350px 2K-legible animated TacticsDrawer
  if (windowMode === 'tactics-drawer') {
    return (
      <div className="w-[356px] bg-transparent p-0.5">
        <TacticsDrawer
          plan={plan}
          db={db}
          ownedAugments={state.ownedAugments}
          isDead={state.board.isDead}
          currentGold={state.board.currentGold}
          collapsed={!showDrawer}
          byokAdvice={byokAdvice}
          selectedTrackId={state.selectedTrackId}
          onSelectTrack={handleSelectTrack}
          onSelectHero={handleSelectHero}
          onToggleCollapse={() => setShowDrawer((v) => !v)}
        />
      </div>
    );
  }

  // Default '/': Full 16:9 Interactive Battlegrounds Workbench
  return (
    <BattlegroundsWorkbench
      db={db}
      state={state}
      plan={plan}
      showHud={showHud}
      showDrawer={showDrawer}
      onToggleHud={() => setShowHud((v) => !v)}
      onToggleDrawer={() => setShowDrawer((v) => !v)}
      onSelectHero={handleSelectHero}
      onBandChange={(band) => setState((prev) => ({ ...prev, band }))}
      onLockCard={handleLockCard}
      onRemoveAugment={(augId) =>
        setState((prev) => ({
          ...prev,
          ownedAugments: prev.ownedAugments.filter((id) => id !== augId),
        }))
      }
      onSimulateOffer={handleSimulateOffer}
      onUpdateBoard={(patch) =>
        setState((prev) => ({ ...prev, board: { ...prev.board, ...patch } }))
      }
      onApplyPreset={handleApplyPreset}
      onResetMatch={() => setState(createInitialState())}
    />
  );
}
export default App;
