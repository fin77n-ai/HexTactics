import { useMemo } from 'react';
import type { MatchState, StatBand, StatsDb, TacticalPlan } from '../types/domain';
import { CardsHud } from './CardsHud';
import { TacticsDrawer } from './TacticsDrawer';

interface WorkbenchProps {
  db: StatsDb;
  state: MatchState;
  plan: TacticalPlan;
  showHud: boolean;
  showDrawer: boolean;
  onToggleHud: () => void;
  onToggleDrawer: () => void;
  onSelectHero: (heroId: string) => void;
  onBandChange: (band: StatBand) => void;
  onLockCard: (augId: string) => void;
  onRemoveAugment: (augId: string) => void;
  onSimulateOffer: (offeredIds: string[], nowMs: number) => void;
  onUpdateBoard: (patch: Partial<MatchState['board']>) => void;
  onApplyPreset: (presetId: string) => void;
  onResetMatch: () => void;
}

const COMMON_COMPONENTS = [
  { id: '1043', name: '反曲弓' },
  { id: '3070', name: '眼泪' },
  { id: '1037', name: '十字镐' },
  { id: '1053', name: '吸血鬼' },
];

export function BattlegroundsWorkbench({
  db,
  state,
  plan,
  showHud,
  showDrawer,
  onToggleHud,
  onToggleDrawer,
  onSelectHero,
  onBandChange,
  onLockCard,
  onRemoveAugment,
  onSimulateOffer,
  onUpdateBoard,
  onApplyPreset,
  onResetMatch,
}: WorkbenchProps) {
  const heroList = useMemo(() => {
    return Object.entries(db.heroesAll).sort((a, b) => a[1].rank - b[1].rank);
  }, [db.heroesAll]);

  const rollRandomOffer = () => {
    const heroAugs = Object.keys(db.heroAugmentsAll[state.heroId] ?? {});
    const pool = heroAugs.length >= 3 ? heroAugs : Object.keys(db.augments);
    const picked: string[] = [];
    while (picked.length < 3 && pool.length > 0) {
      const candidate = pool[Math.floor(Math.random() * pool.length)];
      if (!picked.includes(candidate) && !state.ownedAugments.includes(candidate)) {
        picked.push(candidate);
      }
    }
    onSimulateOffer(picked, Date.now());
  };

  const toggleOwnedItem = (itemId: string) => {
    const exists = state.board.ownedItemIds.includes(itemId);
    const next = exists
      ? state.board.ownedItemIds.filter((id) => id !== itemId)
      : [...state.board.ownedItemIds, itemId];
    onUpdateBoard({ ownedItemIds: next });
  };

  const hasCards = showHud && plan.evaluatedCards.length > 0;

  return (
    <div className="min-h-screen bg-zinc-950 p-3 text-zinc-100">
      {/* Hands-Free Zero-Hotkey Status Banner */}
      <div className="mx-auto mb-2 flex max-w-[1280px] items-center justify-between rounded border border-emerald-500/30 bg-emerald-950/40 px-3 py-1.5 text-[12px] text-emerald-200">
        <span>
          🟢 <b>全自动无感识别已开启（全程无需按快捷键）</b>：进对局自动锁定英雄 · 弹海克斯自动 OCR 推荐 · <b>在游戏里直接左键点原卡自动锁流派</b>（点骰子自动回滚）· 灰屏自动算散件
        </span>
        <span className="shrink-0 text-[11px] text-emerald-300/80">
          最小化本窗口即可后台运行
        </span>
      </div>

      {/* Simulated 16:9 Bright/Icy Howling Abyss Viewport */}
      <div
        className="relative mx-auto aspect-video max-w-[1280px] overflow-hidden rounded border border-zinc-700"
        style={{
          background:
            'linear-gradient(135deg, #3c546e 0%, #6d8eab 38%, #8fb1cd 52%, #5c7c99 72%, #2f4358 100%)',
        }}
      >
        {/* Faint Howling Abyss Diagonal Lane Bridge */}
        <div
          className="pointer-events-none absolute inset-0 opacity-35"
          style={{
            background:
              'linear-gradient(148deg, transparent 32%, rgba(226, 241, 255, 0.45) 45%, rgba(240, 248, 255, 0.55) 50%, rgba(226, 241, 255, 0.45) 55%, transparent 68%)',
          }}
        />

        {/* Dummy Top-Right Game KDA / FPS Bar */}
        <div className="pointer-events-none absolute right-2 top-2 rounded bg-black/55 px-2.5 py-1 font-mono text-[11px] text-zinc-200">
          06:42 · 4/2/9 · 144 FPS · 18ms
        </div>

        {/* Dummy Bottom-Right Minimap */}
        <div className="pointer-events-none absolute bottom-2 right-2 flex h-[136px] w-[136px] items-center justify-center rounded border border-white/25 bg-slate-900/65 text-[11px] text-zinc-300">
          小地图 (Minimap)
        </div>

        {/* Dummy Center-Bottom Skill Bar */}
        <div className="pointer-events-none absolute bottom-2 left-1/2 flex -translate-x-1/2 items-center gap-1.5 rounded border border-white/20 bg-black/60 px-3 py-1.5 font-mono text-[11px] text-zinc-200">
          <span className="rounded bg-white/10 px-2 py-1">Q</span>
          <span className="rounded bg-white/10 px-2 py-1">W</span>
          <span className="rounded bg-white/10 px-2 py-1">E</span>
          <span className="rounded bg-white/10 px-2 py-1">R</span>
          <span className="mx-1 text-zinc-500">|</span>
          <span className="rounded bg-white/10 px-1.5 py-1">D</span>
          <span className="rounded bg-white/10 px-1.5 py-1">F</span>
          <span className="ml-2 text-amber-300">{state.board.currentGold}G</span>
        </div>

        {/* Center Cards Area + Ultra-Thin CardsHud */}
        {hasCards && (
          <div className="absolute left-1/2 top-1/2 w-[56%] -translate-x-1/2 -translate-y-1/2">
            <div className="mb-1.5">
              <CardsHud plan={plan} onLockCard={onLockCard} />
            </div>

            {/* Minimal Dummy Riot Augment Cards */}
            <div
              className={`grid gap-2 ${
                plan.evaluatedCards.length === 4 ? 'grid-cols-4' : 'grid-cols-3'
              }`}
            >
              {plan.evaluatedCards.map((card, idx) => (
                <button
                  key={card.augmentId}
                  type="button"
                  onClick={() => onLockCard(card.augmentId)}
                  className="flex h-36 cursor-pointer flex-col justify-between rounded border border-white/20 bg-slate-950/75 p-2.5 text-left text-zinc-100 hover:border-white/50"
                >
                  <div>
                    <div className="text-[10px] uppercase text-zinc-400">{card.rarity}</div>
                    <div className="mt-1 text-xs font-bold">{card.name}</div>
                  </div>
                  <div className="text-[10px] text-zinc-400">模拟游戏原卡 (Alt+{idx + 1})</div>
                </button>
              ))}
            </div>
          </div>
        )}

        {/* Top-Right Compact Auto-Height TacticsDrawer (below KDA bar, way above Minimap) */}
        <div className="absolute right-2 top-[72px]">
          <TacticsDrawer
            plan={plan}
            db={db}
            ownedAugments={state.ownedAugments}
            isDead={state.board.isDead}
            currentGold={state.board.currentGold}
            collapsed={!showDrawer}
            onToggleCollapse={onToggleDrawer}
            onRemoveAugment={onRemoveAugment}
          />
        </div>
      </div>

      {/* Utilitarian Single-Row Debug Bar BELOW Viewport */}
      <div className="mx-auto mt-2 flex max-w-[1280px] flex-wrap items-center gap-2 rounded border border-zinc-800 bg-zinc-900 px-3 py-1.5 text-[11px] text-zinc-300">
        <span className="font-semibold text-zinc-400">
          仅沙盘调试栏（真机游戏内不存在）|
        </span>

        {/* Hero Picker */}
        <select
          value={state.heroId}
          onChange={(e) => onSelectHero(e.target.value)}
          className="rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 text-[11px] text-zinc-100"
        >
          {heroList.map(([id, h]) => (
            <option key={id} value={id}>
              {h.name} (#{h.rank})
            </option>
          ))}
        </select>

        {/* Band Toggle */}
        <div className="flex overflow-hidden rounded border border-zinc-700">
          <button
            type="button"
            onClick={() => onBandChange('all')}
            className={`cursor-pointer px-1.5 py-0.5 ${
              state.band === 'all' ? 'bg-zinc-200 font-semibold text-zinc-950' : 'bg-zinc-950'
            }`}
          >
            全分段
          </button>
          <button
            type="button"
            onClick={() => onBandChange('top')}
            className={`cursor-pointer px-1.5 py-0.5 ${
              state.band === 'top' ? 'bg-zinc-200 font-semibold text-zinc-950' : 'bg-zinc-950'
            }`}
          >
            Top5%
          </button>
        </div>

        {/* Presets */}
        <div className="flex items-center gap-1">
          {[
            { id: 'kogmaw_ethereal', label: '大嘴虚幻' },
            { id: 'corki_anti_trap', label: '飞机防坑' },
            { id: 'enemy_heartsteel', label: '敌双心之钢' },
            { id: 'grayscreen_1800g', label: '灰屏1800G' },
          ].map((p) => (
            <button
              key={p.id}
              type="button"
              onClick={() => onApplyPreset(p.id)}
              className="cursor-pointer rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 hover:bg-zinc-800"
            >
              {p.label}
            </button>
          ))}
        </div>

        {/* Offer Controls */}
        <button
          type="button"
          onClick={onToggleHud}
          className="cursor-pointer rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 hover:bg-zinc-800"
        >
          发牌:{showHud ? '显' : '隐'}
        </button>
        <button
          type="button"
          onClick={rollRandomOffer}
          className="cursor-pointer rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 hover:bg-zinc-800"
        >
          随机发牌
        </button>

        {/* Grayscreen + Gold + Components */}
        <button
          type="button"
          onClick={() => onUpdateBoard({ isDead: !state.board.isDead })}
          className={`cursor-pointer rounded border px-1.5 py-0.5 ${
            state.board.isDead
              ? 'border-red-500 bg-red-900/50 text-red-200'
              : 'border-zinc-700 bg-zinc-950'
          }`}
        >
          {state.board.isDead ? '灰屏:开' : '灰屏:关'}
        </button>

        <label className="flex items-center gap-1">
          <span>{state.board.currentGold}G</span>
          <input
            type="range"
            min={300}
            max={3500}
            step={50}
            value={state.board.currentGold}
            onChange={(e) => onUpdateBoard({ currentGold: Number(e.target.value) })}
            className="w-16"
          />
        </label>

        <div className="flex items-center gap-1">
          {COMMON_COMPONENTS.map((comp) => {
            const owned = state.board.ownedItemIds.includes(comp.id);
            return (
              <button
                key={comp.id}
                type="button"
                onClick={() => toggleOwnedItem(comp.id)}
                className={`cursor-pointer rounded border px-1 py-0.5 text-[10px] ${
                  owned
                    ? 'border-emerald-500 bg-emerald-950 text-emerald-200'
                    : 'border-zinc-700 bg-zinc-950 text-zinc-400'
                }`}
              >
                {owned ? '✓' : '+'}
                {comp.name}
              </button>
            );
          })}
        </div>

        <button
          type="button"
          onClick={onResetMatch}
          className="ml-auto cursor-pointer rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 hover:bg-zinc-800"
        >
          重置
        </button>
      </div>
    </div>
  );
}
