import {
  AlertTriangle,
  Check,
  ChevronDown,
  ChevronUp,
  Clock,
  Coins,
  Cpu,
  Flame,
  Footprints,
  Gem,
  GripHorizontal,
  Pin,
  Plus,
  Radar,
  RotateCcw,
  Search,
  ShieldAlert,
  ShoppingBag,
  Sparkles,
  Swords,
  Zap,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { filterAugments, filterHeroes, type RarityFilter } from '../bridge/catalogHelpers';
import type { UiScale } from '../hooks/useUiScale';
import type {
  AugmentRarity,
  CatalogSnapshot,
  RatingBand,
  SessionProjection,
} from '../types/session';
import { formatRatePct, formatSignedRatePct } from '../utils/format';
import { GameAvatar } from './GameIcons';
import { ItemIcon } from './ItemIcon';

export type DrawerTab = 'items' | 'tracks';

export function resolveDrawerAutoTab(
  prevOffered: number,
  currOffered: number,
  prevDead: boolean,
  currDead: boolean,
  currentTab: DrawerTab,
): DrawerTab {
  if (prevOffered === 0 && currOffered > 0) {
    return 'tracks';
  }
  if ((prevOffered > 0 && currOffered === 0) || (!prevDead && currDead)) {
    return 'items';
  }
  return currentTab;
}

const AUG_RARITY_PILLS: Array<{ id: RarityFilter; label: string }> = [
  { id: 'all', label: '全部' },
  { id: 'prismatic', label: '棱彩' },
  { id: 'gold', label: '黄金' },
  { id: 'silver', label: '白银' },
];

const THREAT_CHIPS: Array<{
  tag: string;
  label: string;
  icon: 'heal' | 'tank' | 'dive';
}> = [
  { tag: 'heavy_heal', label: '重伤', icon: 'heal' },
  { tag: 'tank_stack', label: '破坦', icon: 'tank' },
  { tag: 'dive_burst', label: '防突', icon: 'dive' },
];

export interface TacticsDrawerProps {
  projection: SessionProjection;
  catalog: CatalogSnapshot;
  collapsed?: boolean;
  defaultTab?: DrawerTab;
  onToggleCollapse?: () => void;
  onTogglePin?: () => void;
  onNudgeDrawerOffset?: (dx: number, dy: number, reset?: boolean) => void;
  onSelectHero: (heroId: string) => void;
  onSetBand: (band: RatingBand) => void;
  onSelectTrack: (trackId: string | null) => void;
  onLockAugment: (augmentId: string) => void;
  onRemoveAugment: (augmentId: string) => void;
  onReplaceLastAugment?: (augmentId: string) => void;
  onToggleOwnedItem?: (itemId: string) => void;
  onSetEnemyMeleeCount?: (count: number | null) => void;
  onToggleThreatTag?: (tag: string) => void;
  onToggleInteractive?: () => void;
  uiScale?: UiScale;
  onCycleUiScale?: () => void;
  compactOverlay?: boolean;
}

function rarityChipStyle(rarity: AugmentRarity, owned: boolean): string {
  if (owned) {
    return 'border-emerald-400/70 bg-emerald-500/20 text-emerald-100';
  }
  switch (rarity) {
    case 'prismatic':
      return 'border-fuchsia-400/45 bg-fuchsia-500/12 text-fuchsia-100';
    case 'gold':
      return 'border-amber-400/45 bg-amber-500/12 text-amber-100';
    default:
      return 'border-white/15 bg-white/[0.06] text-slate-200';
  }
}

function augRarityRing(rarity: AugmentRarity): string {
  if (rarity === 'prismatic') {
    return 'border-cyan-300/70 bg-gradient-to-br from-cyan-500/20 via-fuchsia-500/20 to-amber-400/20 text-cyan-200';
  }
  if (rarity === 'gold') {
    return 'border-amber-400/70 bg-amber-500/20 text-amber-200';
  }
  return 'border-slate-400/50 bg-slate-500/20 text-slate-200';
}

function AugmentIconThumb({
  src,
  name,
  rarity,
  size = 'sm',
}: {
  src?: string;
  name: string;
  rarity: AugmentRarity;
  size?: 'xs' | 'sm';
}) {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
  }, [src]);

  const cls = size === 'xs' ? 'h-5 w-5' : 'h-6 w-6';
  const iconCls = size === 'xs' ? 'h-3 w-3' : 'h-3.5 w-3.5';

  if (!src || failed) {
    return (
      <span
        className={`inline-flex shrink-0 items-center justify-center rounded-md border ${augRarityRing(rarity)} ${cls}`}
        aria-hidden="true"
      >
        <Gem className={iconCls} />
      </span>
    );
  }

  return (
    <img
      src={src}
      alt={name}
      loading="lazy"
      onError={() => setFailed(true)}
      className={`shrink-0 rounded-md border object-cover ${augRarityRing(rarity)} ${cls}`}
    />
  );
}

export function TacticsDrawer({
  projection,
  catalog,
  collapsed = false,
  defaultTab = 'items',
  onToggleCollapse,
  onTogglePin,
  onNudgeDrawerOffset,
  onSelectHero,
  onSelectTrack,
  onLockAugment,
  onRemoveAugment,
  onReplaceLastAugment,
  onToggleOwnedItem,
  onToggleThreatTag,
  compactOverlay = false,
}: TacticsDrawerProps) {
  const { state, plan, ui, champSelect } = projection;
  const [activeTab, setActiveTab] = useState<DrawerTab>(defaultTab);
  const [heroPickerOpen, setHeroPickerOpen] = useState(false);
  const [heroQuery, setHeroQuery] = useState('');
  const [augPickerOpen, setAugPickerOpen] = useState(false);
  const [augQuery, setAugQuery] = useState('');
  const [augRarityPill, setAugRarityPill] = useState<RarityFilter>('all');
  const [selectedTargetAugId, setSelectedTargetAugId] = useState<string | null>(null);
  const dragLastEmitRef = useRef(0);

  // Smart Automatic Page Switching:
  // 0 -> >0 offeredAugments: jump to 'tracks'
  // >0 -> 0 offeredAugments OR isDead false -> true: jump to 'items'
  const prevOfferedLenRef = useRef(state.offeredAugments.length);
  const prevIsDeadRef = useRef(state.board.isDead);

  useEffect(() => {
    const prevOffered = prevOfferedLenRef.current;
    const currOffered = state.offeredAugments.length;
    const prevDead = prevIsDeadRef.current;
    const currDead = state.board.isDead;

    setActiveTab((curr) =>
      resolveDrawerAutoTab(prevOffered, currOffered, prevDead, currDead, curr),
    );

    prevOfferedLenRef.current = currOffered;
    prevIsDeadRef.current = currDead;
  }, [state.offeredAugments.length, state.board.isDead]);

  const handleDragStart = useCallback(
    (e: React.MouseEvent) => {
      if (!onNudgeDrawerOffset) return;
      e.preventDefault();
      e.stopPropagation();
      let lastX = e.screenX;
      let lastY = e.screenY;

      const onMove = (ev: MouseEvent) => {
        const dx = ev.screenX - lastX;
        const dy = ev.screenY - lastY;
        const now = Date.now();
        if ((Math.abs(dx) >= 4 || Math.abs(dy) >= 4) && now - dragLastEmitRef.current >= 24) {
          dragLastEmitRef.current = now;
          lastX = ev.screenX;
          lastY = ev.screenY;
          onNudgeDrawerOffset(dx, dy, false);
        }
      };

      const onUp = (ev: MouseEvent) => {
        const dx = ev.screenX - lastX;
        const dy = ev.screenY - lastY;
        if (dx !== 0 || dy !== 0) {
          onNudgeDrawerOffset(dx, dy, false);
        }
        window.removeEventListener('mousemove', onMove);
        window.removeEventListener('mouseup', onUp);
      };

      window.addEventListener('mousemove', onMove);
      window.addEventListener('mouseup', onUp);
    },
    [onNudgeDrawerOffset],
  );

  const ownedItemIds = useMemo(
    () => new Set(state.board.ownedItems.map((i) => i.id)),
    [state.board.ownedItems],
  );

  const ownedAugmentIds = useMemo(
    () => new Set(state.ownedAugments.map((a) => a.id)),
    [state.ownedAugments],
  );

  const activeThreatTags = useMemo(
    () => new Set(state.board.enemyThreatTags ?? []),
    [state.board.enemyThreatTags],
  );

  const filteredHeroes = useMemo(
    () => filterHeroes(catalog.heroes, heroQuery, 120),
    [catalog.heroes, heroQuery],
  );

  const filteredAugments = useMemo(
    () => filterAugments(catalog.augments, ownedAugmentIds, augQuery, augRarityPill, 80),
    [catalog.augments, ownedAugmentIds, augQuery, augRarityPill],
  );

  const altCandidates = useMemo(() => {
    if (
      state.offeredAugments.length > 0 ||
      state.ownedAugments.length === 0 ||
      (state.lastOfferedAugments ?? []).length === 0
    ) {
      return [];
    }
    return (state.lastOfferedAugments ?? []).filter((a) => !ownedAugmentIds.has(a.id));
  }, [
    state.offeredAugments.length,
    state.ownedAugments.length,
    state.lastOfferedAugments,
    ownedAugmentIds,
  ]);

  const goldInt = Math.max(0, Math.floor(state.board.currentGold));
  const isGrayscreen = state.board.isDead || ui.shopWindowMode === 'grayscreen';
  const showFountainOpening =
    ui.shopWindowMode === 'fountain' ||
    state.board.gameTimeSeconds < 95 ||
    state.board.ownedItems.length <= 2;
  const starterItems = plan.starterBuilds?.[0] ?? [];
  const bootsItems = (plan.recommendedBoots ?? []).slice(0, 2);
  const stageMax = Math.max(4, state.stage, state.ownedAugments.length);
  const showMissingS1Prompt =
    state.ownedAugments.length === 0 && state.board.gameTimeSeconds > 20;

  // Collapsed Top Mini-Capsule (fits 236 × 48 physical bounds)
  if (collapsed) {
    return (
      <aside
        onClick={onToggleCollapse}
        onContextMenu={(e) => e.preventDefault()}
        role="button"
        tabIndex={0}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            onToggleCollapse?.();
          }
        }}
        className="hex-slide-in hx-frosted-shell flex h-[42px] w-full cursor-pointer items-center justify-between gap-2 overflow-hidden rounded-full px-3 text-[#F3EFE6] transition hover:border-[#0ED3C5]/50"
      >
        <div className="flex min-w-0 flex-1 items-center gap-2">
          {onNudgeDrawerOffset && (
            <button
              type="button"
              onMouseDown={handleDragStart}
              onClick={(e) => e.stopPropagation()}
              onDoubleClick={(e) => {
                e.stopPropagation();
                onNudgeDrawerOffset(0, 0, true);
              }}
              className="shrink-0 cursor-grab rounded-full p-0.5 text-slate-300 hover:bg-white/10 hover:text-white active:cursor-grabbing"
              title="按住拖动位置，双击重置"
              aria-label="拖动右侧面板位置"
            >
              <GripHorizontal className="h-3.5 w-3.5" />
            </button>
          )}
          <img
            src={plan.heroIconUrl}
            alt={plan.heroName}
            className="h-6 w-6 shrink-0 rounded-full object-cover ring-1 ring-[#0ED3C5]/70"
          />
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-1.5">
              <span className="truncate text-xs font-bold leading-none text-[#F3EFE6]">
                {plan.heroName}
              </span>
              <span className="font-mono text-[10px] font-bold text-[#F0D598]">{goldInt}G</span>
            </div>
          </div>
        </div>

        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            onToggleCollapse?.();
          }}
          className="inline-flex shrink-0 items-center gap-0.5 whitespace-nowrap rounded-full border border-[#0ED3C5]/50 bg-[#0ED3C5]/15 px-2.5 py-1 text-[11px] font-bold text-[#9DF7F0] transition hover:bg-[#0ED3C5]/30"
        >
          展开
          <ChevronDown className="h-3 w-3 shrink-0" />
        </button>
      </aside>
    );
  }

  return (
    <aside
      data-testid="tactics-drawer-root"
      onContextMenu={(e) => {
        e.preventDefault();
        if (compactOverlay && !ui.drawerPinned && ui.showDrawer) {
          onToggleCollapse?.();
        }
      }}
      className={`hex-slide-in hx-frosted-shell relative w-full rounded-2xl text-[#F3EFE6] ${
        compactOverlay
          ? 'flex max-h-[calc(100vh-8px)] flex-col overflow-hidden'
          : 'w-[396px] overflow-visible'
      }`}
    >
      {/* Top Ambient Hairline */}
      <div className="hx-glass-shell-hairline h-[1.5px] w-full shrink-0" />

      {/* Header: Hero Avatar + Name + Integer Gold Pill + Pin & Collapse */}
      <div className="shrink-0 border-b border-white/[0.1] px-3 pt-2 pb-2.5">
        {onNudgeDrawerOffset && (
          <div className="mb-1 flex justify-center">
            <button
              type="button"
              onMouseDown={handleDragStart}
              onDoubleClick={() => onNudgeDrawerOffset(0, 0, true)}
              className="flex h-3 w-12 cursor-grab items-center justify-center rounded-full text-white/30 transition hover:bg-white/[0.08] hover:text-white/70 active:cursor-grabbing"
              title="按住拖动位置，双击重置"
              aria-label="拖动右侧面板位置"
            >
              <GripHorizontal className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        <div className="flex items-center justify-between gap-2">
          <div className="flex min-w-0 flex-1 items-center gap-2">
            <button
              type="button"
              onClick={() => setHeroPickerOpen((v) => !v)}
              className="shrink-0"
              title="点击切换英雄"
            >
              <img
                src={plan.heroIconUrl}
                alt={plan.heroName}
                className="h-8 w-8 rounded-xl border border-white/20 object-cover shadow-md transition hover:border-[#0ED3C5]/70"
              />
            </button>
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => setHeroPickerOpen((v) => !v)}
                  className="hud-text-shadow truncate text-base font-extrabold text-white transition hover:text-[#0ED3C5]"
                >
                  {plan.heroName}
                </button>
                <span
                  data-testid="drawer-gold-pill"
                  className="hx-frosted-pill inline-flex shrink-0 items-center gap-0.5 border-amber-300/60 bg-amber-500/20 px-2.5 py-0.5 font-mono text-xs font-extrabold tabular-nums text-amber-300"
                >
                  {goldInt}G
                </span>
              </div>
              <div className="mt-0.5 flex items-center gap-1.5 text-xs font-semibold tabular-nums text-slate-200">
                <span>胜率 {formatRatePct(plan.heroBaseWinRate)}</span>
                <span className="text-white/30">·</span>
                <span className="truncate text-cyan-200">加点 {plan.skillOrder}</span>
              </div>
            </div>
          </div>

          <div className="flex shrink-0 items-center gap-1">
            {onTogglePin && (
              <button
                type="button"
                onClick={onTogglePin}
                className={`inline-flex h-7 w-7 items-center justify-center rounded-lg border transition ${
                  ui.drawerPinned
                    ? 'border-[#0ED3C5]/50 bg-[#0ED3C5]/20 text-[#9DF7F0]'
                    : 'border-white/15 bg-white/[0.06] text-slate-300 hover:text-white'
                }`}
                title={ui.drawerPinned ? '已钉住（选牌后保持展开）' : '钉住面板'}
                aria-label={ui.drawerPinned ? '已钉住' : '钉住'}
              >
                <Pin className="h-3.5 w-3.5" />
              </button>
            )}
            {onToggleCollapse && (
              <button
                type="button"
                onClick={onToggleCollapse}
                className="inline-flex h-7 w-7 items-center justify-center rounded-lg border border-white/15 bg-white/[0.06] text-[#9DF7F0] transition hover:border-[#0ED3C5]/50 hover:bg-[#0ED3C5]/20"
                title="收起右侧面板"
                aria-label="收起右侧面板"
              >
                <ChevronUp className="h-4 w-4" />
              </button>
            )}
          </div>
        </div>

        {/* 2-Tab High-Contrast Segmented Control */}
        <div
          role="tablist"
          aria-label="战术面板视图切换"
          className="mt-2.5 grid grid-cols-2 gap-1.5 rounded-xl border border-white/20 bg-black/45 p-1"
        >
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === 'items'}
            data-testid="drawer-tab-items"
            onClick={() => setActiveTab('items')}
            className={`inline-flex items-center justify-center gap-1.5 rounded-lg py-1.5 text-[13px] font-extrabold transition ${
              activeTab === 'items'
                ? 'bg-amber-400/25 text-white shadow-sm ring-1 ring-amber-300/70'
                : 'text-slate-200 hover:bg-white/10 hover:text-white'
            }`}
          >
            <Swords className="h-4 w-4 text-amber-300" />
            实时出装
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === 'tracks'}
            data-testid="drawer-tab-tracks"
            onClick={() => setActiveTab('tracks')}
            className={`relative inline-flex items-center justify-center gap-1.5 rounded-lg py-1.5 text-[13px] font-extrabold transition ${
              activeTab === 'tracks'
                ? 'bg-[#0ED3C5]/30 text-white shadow-sm ring-1 ring-[#0ED3C5]/80'
                : 'text-slate-200 hover:bg-white/10 hover:text-white'
            }`}
          >
            <Sparkles className="h-4 w-4 text-[#0ED3C5]" />
            海克斯流派
            {state.offeredAugments.length > 0 && (
              <span
                data-testid="tracks-offer-badge"
                className="inline-flex h-2.5 w-2.5 rounded-full bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.95)]"
              />
            )}
          </button>
        </div>
      </div>

      {/* Searchable Hero Picker Popover */}
      {heroPickerOpen && (
        <div className="hx-frosted-shell absolute top-14 right-3 left-3 z-30 rounded-2xl p-3">
          <div className="mb-2 flex items-center gap-2 rounded-xl border border-white/15 bg-black/35 px-2.5 py-1.5">
            <Search className="h-3.5 w-3.5 text-slate-300" />
            <input
              type="text"
              value={heroQuery}
              onChange={(e) => setHeroQuery(e.target.value)}
              placeholder="搜中文名 / 俗称 / slug..."
              className="w-full bg-transparent text-xs text-white outline-none placeholder:text-slate-400"
              autoFocus
            />
          </div>
          <div className="grid max-h-52 grid-cols-2 gap-1.5 overflow-y-auto">
            {filteredHeroes.map((h) => (
              <button
                key={h.id}
                type="button"
                onClick={() => {
                  onSelectHero(h.id);
                  setHeroPickerOpen(false);
                  setHeroQuery('');
                }}
                className={`flex items-center gap-2 rounded-xl border px-2 py-1.5 text-left text-xs transition ${
                  h.id === state.heroId
                    ? 'border-[#0ED3C5]/60 bg-[#0ED3C5]/20 text-white'
                    : 'border-white/10 bg-white/[0.04] text-slate-200 hover:border-white/25'
                }`}
              >
                <GameAvatar src={h.iconUrl} name={h.name} size="xs" />
                <span className="truncate font-bold">{h.name}</span>
              </button>
            ))}
          </div>
        </div>
      )}

      {/* Body: Zero-Scroll Focused Content */}
      <div
        className={`flex flex-col gap-2.5 p-3 text-xs ${
          compactOverlay ? 'flex-1 overflow-y-auto overscroll-contain' : ''
        }`}
      >
        {/* ================= PAGE 1: 实时出装 ================= */}
        {activeTab === 'items' && (
          <div data-testid="drawer-page-items" className="flex flex-col gap-2.5">
            {/* Compact Champ Select Bench Swap Radar when in Lobby */}
            {champSelect?.active && !state.hasLiveMatch && (
              <section
                data-testid="champ-select-bench-radar"
                className="hx-frosted-card border-[#0ED3C5]/40 p-2.5"
              >
                <div className="mb-1.5 flex items-center justify-between gap-2">
                  <span className="inline-flex items-center gap-1.5 text-xs font-bold text-[#F3EFE6]">
                    <Radar className="h-3.5 w-3.5 text-[#0ED3C5]" />
                    选人备战席胜率雷达
                  </span>
                  <span className="hx-frosted-pill inline-flex items-center gap-1 border-[#0ED3C5]/40 bg-[#0ED3C5]/15 px-2 py-0.5 font-mono text-[10px] font-bold tabular-nums text-[#9DF7F0]">
                    <Clock className="h-2.5 w-2.5" />
                    {Math.max(0, Math.ceil(champSelect.timeLeftSec))}s
                  </span>
                </div>
                {champSelect.swapAdvice && (
                  <div
                    className={`mb-1.5 rounded-lg border px-2 py-1 text-[11px] font-semibold ${
                      champSelect.bestSwapHeroId
                        ? 'border-emerald-400/50 bg-emerald-500/15 text-emerald-100'
                        : 'border-white/10 bg-black/25 text-slate-200'
                    }`}
                  >
                    {champSelect.swapAdvice}
                  </div>
                )}
                {champSelect.benchHeroes.length > 0 && (
                  <div className="flex flex-col gap-1">
                    {champSelect.benchHeroes.slice(0, 4).map((hero) => (
                      <button
                        key={hero.heroId}
                        type="button"
                        onClick={() => onSelectHero(hero.heroId)}
                        className={`flex items-center justify-between gap-2 rounded-lg border px-2 py-1 text-left transition ${
                          champSelect.bestSwapHeroId === hero.heroId
                            ? 'border-emerald-400/55 bg-emerald-500/15 text-white'
                            : 'border-white/10 bg-white/[0.04] text-slate-200 hover:border-[#0ED3C5]/45'
                        }`}
                      >
                        <div className="flex min-w-0 items-center gap-1.5">
                          <GameAvatar src={hero.iconUrl} name={hero.name} size="xs" />
                          <span className="truncate text-[11px] font-bold">{hero.name}</span>
                        </div>
                        <div className="flex shrink-0 items-center gap-1.5 font-mono text-[11px] tabular-nums">
                          <span>{formatRatePct(hero.winRate)}</span>
                          <span
                            className={
                              hero.deltaVsCurrent >= 0 ? 'text-emerald-300' : 'text-rose-300'
                            }
                          >
                            {formatSignedRatePct(hero.deltaVsCurrent)}
                          </span>
                        </div>
                      </button>
                    ))}
                  </div>
                )}
              </section>
            )}

            {/* Grayscreen / Fountain Shopping Banner */}
            {isGrayscreen ? (
              <section
                data-testid="grayscreen-respawn-banner"
                className="hx-frosted-card hex-pulse-amber border-amber-400/65 bg-amber-500/18 p-3"
              >
                <div className="mb-1.5 flex items-center justify-between gap-2 text-xs">
                  <span className="inline-flex items-center gap-1 font-extrabold text-amber-100">
                    <Clock className="h-3.5 w-3.5 text-amber-300" />
                    灰屏买装 · 复活 {Math.ceil(state.board.respawnTimer ?? 0)}s
                  </span>
                  <span className="font-mono font-extrabold tabular-nums text-amber-300">
                    {plan.shoppingPlan.remainingGoldToFinish === 0
                      ? '金币已够直出成装'
                      : `还差 ${plan.shoppingPlan.remainingGoldToFinish}G`}
                  </span>
                </div>

                {plan.shoppingPlan.immediateBuys.length > 0 && (
                  <div
                    data-testid="grayscreen-shopping-brief"
                    className="mb-1.5 flex flex-wrap gap-1.5"
                  >
                    {plan.shoppingPlan.immediateBuys.map((item) => (
                      <button
                        key={item.id}
                        type="button"
                        onClick={() => onToggleOwnedItem?.(item.id)}
                        className="inline-flex items-center gap-1.5 rounded-lg border border-amber-300/60 bg-amber-500/25 px-2.5 py-1 text-xs font-bold text-amber-100 hover:bg-amber-500/35"
                      >
                        <ItemIcon
                          itemId={item.id}
                          name={item.name}
                          iconUrl={item.iconUrl}
                          className="h-5 w-5 rounded"
                        />
                        <span>{item.name}</span>
                        <span className="font-mono text-xs font-extrabold text-amber-300">
                          {item.gold}G
                        </span>
                      </button>
                    ))}
                  </div>
                )}

                <p className="text-[13px] font-bold leading-snug text-amber-100">
                  {plan.shoppingPlan.rationale}
                </p>
              </section>
            ) : (
              <section className="hx-frosted-card p-3">
                <div className="mb-1.5 flex items-center justify-between text-xs">
                  <span className="inline-flex items-center gap-1 font-extrabold text-amber-300">
                    <ShoppingBag className="h-3.5 w-3.5" />
                    泉水立购
                  </span>
                  <span className="inline-flex items-center gap-1 font-mono font-extrabold tabular-nums text-amber-300">
                    <Coins className="h-3.5 w-3.5" />
                    {plan.shoppingPlan.remainingGoldToFinish === 0
                      ? '金币已够直出成装'
                      : `还差 ${plan.shoppingPlan.remainingGoldToFinish}G`}
                  </span>
                </div>
                {plan.shoppingPlan.immediateBuys.length > 0 && (
                  <div className="mb-1.5 flex flex-wrap gap-1.5">
                    {plan.shoppingPlan.immediateBuys.map((item) => (
                      <button
                        key={item.id}
                        type="button"
                        onClick={() => onToggleOwnedItem?.(item.id)}
                        className="inline-flex items-center gap-1.5 rounded-lg border border-amber-300/45 bg-amber-500/20 px-2.5 py-1 text-xs font-bold text-amber-100 hover:bg-amber-500/30"
                      >
                        <ItemIcon
                          itemId={item.id}
                          name={item.name}
                          iconUrl={item.iconUrl}
                          className="h-5 w-5 rounded"
                        />
                        <span>{item.name}</span>
                        <span className="font-mono text-xs font-extrabold text-amber-300">
                          {item.gold}G
                        </span>
                      </button>
                    ))}
                  </div>
                )}
                <p className="line-clamp-2 text-xs font-bold text-slate-100">
                  {plan.shoppingPlan.rationale}
                </p>
              </section>
            )}

            {/* Starter & Boots Row */}
            {showFountainOpening && (starterItems.length > 0 || bootsItems.length > 0) ? (
              <section
                data-testid="fountain-starter-boots"
                className="hx-frosted-card flex flex-col gap-1.5 p-2.5"
              >
                {starterItems.length > 0 && (
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="text-[10px] font-bold text-[#9DF7F0]">海斗出门装</span>
                    {starterItems.map((item) => {
                      const owned = ownedItemIds.has(item.id);
                      return (
                        <button
                          key={item.id}
                          type="button"
                          onClick={() => onToggleOwnedItem?.(item.id)}
                          className={`inline-flex items-center gap-1 rounded-lg border px-1.5 py-0.5 text-[11px] font-semibold transition ${
                            owned
                              ? 'border-emerald-400/60 bg-emerald-500/20 text-emerald-100'
                              : 'border-white/15 bg-white/[0.05] text-slate-100 hover:border-[#0ED3C5]/50'
                          }`}
                        >
                          <ItemIcon
                            itemId={item.id}
                            name={item.name}
                            iconUrl={item.iconUrl}
                            className="h-4 w-4 rounded"
                          />
                          <span>{item.name}</span>
                        </button>
                      );
                    })}
                  </div>
                )}
                {bootsItems.length > 0 && (
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="inline-flex items-center gap-0.5 text-[10px] font-bold text-[#F0D598]">
                      <Footprints className="h-3 w-3 text-[#0ED3C5]" />
                      本命鞋
                    </span>
                    {bootsItems.map((boot) => {
                      const owned = ownedItemIds.has(boot.id);
                      return (
                        <button
                          key={boot.id}
                          type="button"
                          onClick={() => onToggleOwnedItem?.(boot.id)}
                          className={`inline-flex items-center gap-1 rounded-lg border px-1.5 py-0.5 text-[11px] font-semibold transition ${
                            owned
                              ? 'border-emerald-400/60 bg-emerald-500/20 text-emerald-100'
                              : 'border-[#F0D598]/30 bg-[#F0D598]/10 text-[#F3EFE6]'
                          }`}
                        >
                          <ItemIcon
                            itemId={boot.id}
                            name={boot.name}
                            iconUrl={boot.iconUrl}
                            className="h-4 w-4 rounded"
                          />
                          <span>{boot.name}</span>
                        </button>
                      );
                    })}
                  </div>
                )}
              </section>
            ) : (
              bootsItems.length > 0 && (
                <div className="flex flex-wrap items-center gap-1.5 px-0.5">
                  <span className="inline-flex items-center gap-0.5 text-[10px] font-bold text-[#F0D598]">
                    <Footprints className="h-3 w-3 text-[#0ED3C5]" />
                    本命鞋
                  </span>
                  {bootsItems.map((boot) => (
                    <button
                      key={boot.id}
                      type="button"
                      onClick={() => onToggleOwnedItem?.(boot.id)}
                      className={`inline-flex items-center gap-1 rounded-lg border px-2 py-0.5 text-[11px] font-medium transition ${
                        ownedItemIds.has(boot.id)
                          ? 'border-emerald-400/60 bg-emerald-500/20 text-emerald-100'
                          : 'border-white/15 bg-white/[0.05] text-slate-200'
                      }`}
                    >
                      <ItemIcon
                        itemId={boot.id}
                        name={boot.name}
                        iconUrl={boot.iconUrl}
                        className="h-4 w-4 rounded"
                      />
                      <span>{boot.name}</span>
                    </button>
                  ))}
                </div>
              )
            )}

            {/* Prominent High-Contrast Augment x Track Synergy Driver Banner */}
            <section
              data-testid="synergy-driver-banner"
              className={`hx-frosted-card p-3 ${
                state.ownedAugments.length > 0
                  ? 'border-[#0ED3C5]/65 bg-gradient-to-br from-[#0ED3C5]/20 via-[#0A101E]/90 to-amber-500/14'
                  : 'border-white/20 bg-gradient-to-br from-slate-800/45 via-[#0A101E]/90 to-slate-900/60'
              }`}
            >
              <div className="flex items-center justify-between gap-2">
                <button
                  type="button"
                  onClick={() => setActiveTab('tracks')}
                  className="flex min-w-0 flex-1 items-center gap-1.5 text-left transition hover:text-cyan-200"
                >
                  <Sparkles
                    className={`h-4 w-4 shrink-0 ${
                      state.ownedAugments.length > 0 ? 'text-[#0ED3C5]' : 'text-slate-300'
                    }`}
                  />
                  <span className="hud-text-shadow truncate text-[13px] sm:text-sm font-extrabold text-white">
                    ✨ 海克斯 × 流派驱动
                  </span>
                </button>
                {showMissingS1Prompt ? (
                  <button
                    type="button"
                    onClick={() => {
                      setActiveTab('tracks');
                      setAugPickerOpen(true);
                    }}
                    className="shrink-0 rounded-full border border-[#0ED3C5]/60 bg-[#0ED3C5]/20 px-2.5 py-0.5 text-xs font-extrabold text-cyan-100 transition hover:bg-[#0ED3C5]/35"
                  >
                    + 补录海克斯
                  </button>
                ) : (
                  <button
                    type="button"
                    onClick={() => setActiveTab('tracks')}
                    className="shrink-0 text-xs font-bold text-cyan-200 hover:text-white"
                  >
                    切流派 ›
                  </button>
                )}
              </div>

              {state.ownedAugments.length > 0 ? (
                <>
                  <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
                    <span
                      data-testid="synergy-active-badge"
                      className="inline-flex items-center gap-1 rounded-md border border-amber-300/70 bg-amber-500/25 px-2 py-0.5 text-xs font-extrabold text-amber-100"
                    >
                      ⚡ 已随海克斯实时变阵
                    </span>
                    <span className="rounded-md border border-[#0ED3C5]/50 bg-[#0ED3C5]/20 px-2 py-0.5 text-xs font-extrabold text-cyan-100">
                      流派：{plan.activeTrack ? plan.activeTrack.name : '智能最优'}
                    </span>
                  </div>

                  <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
                    {state.ownedAugments.slice(0, 4).map((aug) => (
                      <span
                        key={aug.id}
                        className="inline-flex items-center gap-1 rounded-md border border-emerald-400/60 bg-emerald-500/20 py-0.5 pr-1 pl-1.5 text-xs font-extrabold text-emerald-100"
                      >
                        <AugmentIconThumb
                          src={aug.iconUrl}
                          name={aug.name}
                          rarity={aug.rarity}
                          size="xs"
                        />
                        <span>已拿：{aug.name}</span>
                        <button
                          type="button"
                          onClick={() => onRemoveAugment(aug.id)}
                          title={`移除 ${aug.name} 并重算出装`}
                          aria-label={`移除 ${aug.name}`}
                          className="ml-0.5 inline-flex h-4 w-4 items-center justify-center rounded border border-white/15 bg-black/30 text-[10px] font-extrabold leading-none text-white/85 transition hover:border-rose-400 hover:bg-rose-500/85 hover:text-white"
                        >
                          ×
                        </button>
                      </span>
                    ))}
                  </div>

                  {plan.buildPhaseLabel && (
                    <p className="hud-text-shadow mt-1.5 text-xs font-bold leading-snug text-amber-200">
                      {plan.buildPhaseLabel}
                    </p>
                  )}
                </>
              ) : (
                <div className="mt-1.5 flex flex-col gap-1">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span
                      data-testid="synergy-baseline-badge"
                      className="rounded-md border border-white/20 bg-white/[0.08] px-2 py-0.5 text-xs font-bold text-slate-200"
                    >
                      待选海克斯 · 基础推荐出装（选牌后自动根据海克斯变阵）
                    </span>
                  </div>
                  <span className="text-[11px] font-semibold text-slate-300">
                    当前流派：{plan.activeTrack ? plan.activeTrack.name : '智能最优'}
                  </span>
                </div>
              )}
            </section>

            {/* Core 3 Items + Pure Flex Items */}
            <section className="hx-frosted-card p-3">
              <div className="mb-2.5 flex items-center justify-between gap-2">
                <span className="hud-text-shadow text-[13px] sm:text-sm font-extrabold text-white">
                  核心三件套
                </span>
                {plan.buildPhaseLabel && (
                  <span className="truncate rounded-full border border-amber-300/50 bg-amber-500/20 px-2.5 py-0.5 text-xs font-extrabold text-amber-200">
                    {plan.buildPhaseLabel}
                  </span>
                )}
              </div>

              <div className="grid grid-cols-3 gap-2">
                {plan.coreItems.slice(0, 3).map((item, idx) => {
                  const owned = ownedItemIds.has(item.id);
                  const isSynergyBoosted = state.ownedAugments.length > 0 && idx === 0;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => onToggleOwnedItem?.(item.id)}
                      className={`relative flex flex-col items-center gap-1.5 rounded-xl border p-2 text-center transition ${
                        owned
                          ? 'border-emerald-400/80 bg-emerald-500/20'
                          : isSynergyBoosted
                            ? 'border-[#0ED3C5]/75 bg-[#0ED3C5]/12 hover:border-[#0ED3C5]'
                            : 'border-amber-300/35 bg-white/[0.06] hover:border-amber-300/70'
                      }`}
                    >
                      <span className="text-xs font-extrabold text-slate-200">#{idx + 1}</span>
                      {owned && (
                        <span className="absolute top-1.5 right-1.5 inline-flex h-4 w-4 items-center justify-center rounded-full bg-emerald-400 text-[#05101C]">
                          <Check className="h-2.5 w-2.5 stroke-[3]" />
                        </span>
                      )}
                      <ItemIcon
                        itemId={item.id}
                        name={item.name}
                        iconUrl={item.iconUrl}
                        className={`h-10 w-10 rounded-lg border-2 shadow-md ${
                          owned
                            ? 'border-emerald-400'
                            : isSynergyBoosted
                              ? 'border-[#0ED3C5]'
                              : 'border-amber-300/80'
                        }`}
                      />
                      {isSynergyBoosted && (
                        <span
                          data-testid="core-item-synergy-tag"
                          className="rounded border border-[#0ED3C5]/60 bg-[#0ED3C5]/20 px-1.5 py-0.5 text-[10px] font-extrabold leading-none text-cyan-100"
                        >
                          ⚡海克斯联动
                        </span>
                      )}
                      <span className="hud-text-shadow line-clamp-1 text-[13px] sm:text-sm font-extrabold text-white">
                        {item.name}
                      </span>
                      <span className="font-mono text-xs font-extrabold tabular-nums text-amber-300">
                        {item.gold}G
                      </span>
                    </button>
                  );
                })}
              </div>

              {plan.flexItems.length > 0 && (
                <div className="mt-2.5 flex flex-wrap items-center gap-1.5 border-t border-white/15 pt-2.5">
                  <span className="text-xs font-extrabold text-slate-200">备选</span>
                  {plan.flexItems.slice(0, 4).map((item) => {
                    const owned = ownedItemIds.has(item.id);
                    return (
                      <button
                        key={item.id}
                        type="button"
                        onClick={() => onToggleOwnedItem?.(item.id)}
                        className={`inline-flex items-center gap-1.5 rounded-lg border px-2 py-1 text-xs font-bold transition ${
                          owned
                            ? 'border-emerald-400/70 bg-emerald-500/20 text-emerald-100'
                            : 'border-white/20 bg-white/[0.06] text-slate-100 hover:border-white/35'
                        }`}
                      >
                        <ItemIcon
                          itemId={item.id}
                          name={item.name}
                          iconUrl={item.iconUrl}
                          className="h-5 w-5 rounded"
                        />
                        <span>{item.name}</span>
                      </button>
                    );
                  })}
                </div>
              )}
            </section>

            {/* Compact Threat Counter Strip */}
            <div className="grid grid-cols-3 gap-1.5">
              {THREAT_CHIPS.map((chip) => {
                const active = activeThreatTags.has(chip.tag);
                return (
                  <button
                    key={chip.tag}
                    type="button"
                    data-testid={`threat-chip-${chip.tag}`}
                    onClick={() => onToggleThreatTag?.(chip.tag)}
                    className={`inline-flex items-center justify-center gap-1 rounded-xl border px-2 py-1.5 text-[11px] font-bold transition ${
                      active
                        ? 'border-rose-400/70 bg-rose-500/25 text-rose-100'
                        : 'border-white/12 bg-white/[0.05] text-slate-200 hover:border-white/25'
                    }`}
                  >
                    {chip.icon === 'heal' && <Flame className="h-3 w-3 text-rose-300" />}
                    {chip.icon === 'tank' && <ShieldAlert className="h-3 w-3 text-amber-300" />}
                    {chip.icon === 'dive' && <Swords className="h-3 w-3 text-orange-300" />}
                    <span>{chip.label}</span>
                  </button>
                );
              })}
            </div>

            {/* Compact Counter Alert if active */}
            {plan.counterAlerts.length > 0 && (
              <div className="rounded-xl border border-rose-500/45 bg-rose-500/15 px-2.5 py-1.5 text-[11px] text-rose-100">
                <div className="flex items-center gap-1 font-bold text-rose-200">
                  <AlertTriangle className="h-3.5 w-3.5 text-rose-300" />
                  {plan.counterAlerts[0]!.badge}
                </div>
              </div>
            )}
          </div>
        )}

        {/* ================= PAGE 2: 海克斯流派 ================= */}
        {activeTab === 'tracks' && (
          <div data-testid="drawer-page-tracks" className="flex flex-col gap-2.5">
            {/* Owned S1-S4 Augments Bar + Inline '+ 补录' Picker */}
            <section className="hx-frosted-card p-2.5">
              <div className="mb-2 flex items-center justify-between gap-2">
                <div className="flex items-center gap-1">
                  {Array.from({ length: stageMax }, (_, i) => i + 1).map((s) => (
                    <span
                      key={s}
                      className={`rounded-md px-1.5 py-0.5 font-mono text-[10px] font-bold tabular-nums ${
                        s === state.stage
                          ? 'bg-[#0ED3C5] text-[#05101C]'
                          : s < state.stage
                            ? 'bg-white/20 text-white'
                            : 'bg-white/[0.06] text-slate-400'
                      }`}
                    >
                      S{s}
                    </span>
                  ))}
                </div>

                <button
                  type="button"
                  data-testid="drawer-add-augment-btn"
                  onClick={() => setAugPickerOpen((v) => !v)}
                  className="inline-flex items-center gap-1 rounded-lg border border-[#0ED3C5]/45 bg-[#0ED3C5]/15 px-2 py-0.5 text-[11px] font-bold text-[#9DF7F0] transition hover:bg-[#0ED3C5]/25"
                >
                  <Plus className="h-3 w-3" />
                  补录
                </button>
              </div>

              {state.ownedAugments.length > 0 ? (
                <div className="flex flex-wrap gap-1.5">
                  {state.ownedAugments.map((aug) => (
                    <div
                      key={aug.id}
                      className={`hx-aug-tooltip-wrap inline-flex items-center gap-1.5 rounded-lg border py-0.5 pr-1 pl-1 text-xs font-semibold ${rarityChipStyle(
                        aug.rarity,
                        true,
                      )}`}
                    >
                      <AugmentIconThumb
                        src={aug.iconUrl}
                        name={aug.name}
                        rarity={aug.rarity}
                        size="xs"
                      />
                      <span className="max-w-[110px] truncate">{aug.name}</span>
                      <button
                        type="button"
                        onClick={() => onRemoveAugment(aug.id)}
                        title="点击移除此海克斯"
                        aria-label={`移除 ${aug.name}`}
                        className="ml-0.5 inline-flex items-center justify-center rounded border border-white/15 bg-black/30 px-1 py-0.5 text-[10px] font-extrabold leading-none text-white/85 transition hover:border-rose-400 hover:bg-rose-500/85 hover:text-white"
                      >
                        ✕
                      </button>
                      {aug.desc && (
                        <div className="hx-aug-tooltip" role="tooltip">
                          <div className="mb-0.5 font-bold text-[#9DF7F0]">{aug.name}</div>
                          <div>{aug.desc}</div>
                        </div>
                      )}
                    </div>
                  ))}
                </div>
              ) : (
                <div className="text-[11px] text-slate-300">
                  尚未锁定海克斯，点右上角「+ 补录」可秒加
                </div>
              )}

              {/* One-click mis-lock correction */}
              {onReplaceLastAugment && altCandidates.length > 0 && (
                <div className="mt-2 flex flex-wrap items-center gap-1 rounded-lg border border-amber-400/35 bg-amber-500/15 px-2 py-1 text-[10px]">
                  <span className="inline-flex items-center gap-1 font-semibold text-amber-200">
                    <RotateCcw className="h-3 w-3" />
                    识别有误？一键改选：
                  </span>
                  {altCandidates.map((alt) => (
                    <button
                      key={alt.id}
                      type="button"
                      onClick={() => onReplaceLastAugment(alt.id)}
                      className="rounded border border-[#0ED3C5]/50 bg-[#0ED3C5]/15 px-1.5 py-0.5 font-bold text-[#9DF7F0] hover:bg-[#0ED3C5]/30"
                    >
                      ⇄ {alt.name}
                    </button>
                  ))}
                </div>
              )}

              {/* Inline Searchable Augment Picker */}
              {augPickerOpen && (
                <div
                  data-testid="drawer-augment-picker"
                  className="mt-2 rounded-xl border border-white/15 bg-black/35 p-2"
                >
                  <input
                    type="text"
                    aria-label="搜索海克斯补录"
                    value={augQuery}
                    onChange={(e) => setAugQuery(e.target.value)}
                    placeholder="输入中文名如 高压锅 / 虚幻武器..."
                    className="mb-1.5 w-full rounded-lg border border-white/15 bg-white/[0.06] px-2.5 py-1.5 text-xs text-white outline-none placeholder:text-slate-400"
                    autoFocus
                  />
                  <div className="mb-1.5 flex flex-wrap gap-1">
                    {AUG_RARITY_PILLS.map((pill) => (
                      <button
                        key={pill.id}
                        type="button"
                        onClick={() => setAugRarityPill(pill.id)}
                        className={`rounded-md px-2 py-0.5 text-[10px] font-semibold transition ${
                          augRarityPill === pill.id
                            ? 'bg-[#0ED3C5]/25 text-[#9DF7F0]'
                            : 'bg-white/[0.05] text-slate-300 hover:text-white'
                        }`}
                      >
                        {pill.label}
                      </button>
                    ))}
                  </div>
                  <div className="flex max-h-36 flex-wrap gap-1 overflow-y-auto">
                    {filteredAugments.map((a) => (
                      <button
                        key={a.id}
                        type="button"
                        onClick={() => {
                          onLockAugment(a.id);
                          setAugPickerOpen(false);
                          setAugQuery('');
                        }}
                        className="rounded-lg border border-white/12 bg-white/[0.06] px-2 py-1 text-[11px] font-medium text-slate-100 hover:border-[#0ED3C5]/60 hover:bg-[#0ED3C5]/15"
                      >
                        + {a.name}
                      </button>
                    ))}
                  </div>
                </div>
              )}
            </section>

            {/* Current Offered Cards Quick-Pick Bar (1-click lock + switch to 实时出装) */}
            {(state.offeredAugments.length > 0 || plan.scoredCards.length > 0) && (
              <section
                data-testid="tracks-quick-pick-bar"
                className="hx-frosted-card border-[#0ED3C5]/55 bg-[#0ED3C5]/10 p-3"
              >
                <div className="mb-2 flex items-center justify-between gap-2 text-xs">
                  <span className="inline-flex items-center gap-1 font-extrabold text-cyan-100">
                    <Zap className="h-3.5 w-3.5 text-[#0ED3C5]" />
                    本轮候选 · 点击秒锁（立即锁入并重算出装）
                  </span>
                  <span className="text-xs font-semibold text-slate-200">
                    按「{plan.activeTrack ? plan.activeTrack.name : '智能最优'}」
                  </span>
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {(plan.scoredCards.length > 0
                    ? plan.scoredCards.map((card) => ({
                        id: card.augmentId,
                        name: card.name,
                        rarity: card.rarity,
                        iconUrl: card.iconUrl,
                        score: card.score as number | null,
                      }))
                    : state.offeredAugments.map((augId) => {
                        const found = catalog.augments.find((a) => a.id === augId);
                        return {
                          id: augId,
                          name: found?.name ?? augId,
                          rarity: (found?.rarity ?? 'silver') as AugmentRarity,
                          iconUrl: found?.iconUrl,
                          score: null as number | null,
                        };
                      })
                  ).map((item) => (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => {
                        onLockAugment(item.id);
                        setActiveTab('items');
                      }}
                      className="inline-flex items-center gap-1.5 rounded-lg border border-[#0ED3C5]/55 bg-[#0ED3C5]/20 px-2.5 py-1 text-xs font-extrabold text-white transition hover:bg-[#0ED3C5]/35"
                    >
                      <AugmentIconThumb
                        src={item.iconUrl}
                        name={item.name}
                        rarity={item.rarity}
                        size="xs"
                      />
                      <span>{item.name}</span>
                      {item.score !== null && (
                        <span className="font-mono text-xs font-extrabold text-amber-200">
                          {item.score}
                        </span>
                      )}
                    </button>
                  ))}
                </div>
              </section>
            )}

            {/* Primary Auto-Track Button */}
            <button
              type="button"
              onClick={() => onSelectTrack(null)}
              className={`hx-frosted-card flex items-center justify-between gap-2 px-3 py-2.5 text-left ${
                state.selectedTrackId === null ? 'border-[#0ED3C5]/75 bg-[#0ED3C5]/20' : ''
              }`}
            >
              <span className="inline-flex items-center gap-1.5 text-[13px] font-extrabold text-cyan-100">
                <Cpu className="h-4 w-4 text-[#0ED3C5]" />
                智能最优 · 实时动态
              </span>
              {state.selectedTrackId === null && plan.activeTrack && (
                <span className="rounded-full bg-[#0ED3C5]/30 px-2 py-0.5 font-mono text-xs font-extrabold text-cyan-100">
                  {Math.round(plan.activeTrack.affinityScore)}%
                </span>
              )}
            </button>

            {/* Top 3 Recommended Tracks Glass Cards */}
            {plan.recommendedTracks.slice(0, 3).map((t) => {
              const isManuallyLocked = state.selectedTrackId === t.id;
              const active =
                isManuallyLocked ||
                (state.selectedTrackId === null && plan.activeTrack?.id === t.id);
              const targetAugs = (t.targetAugments ?? []).slice(0, 5);
              const trackCoreItems = (t.coreItemPreviews ?? []).slice(0, 3);
              return (
                <div
                  key={t.id}
                  className={`hx-frosted-card overflow-hidden ${
                    isManuallyLocked
                      ? 'border-amber-300/80 ring-1 ring-amber-300/45'
                      : active
                        ? 'border-[#0ED3C5]/75 ring-1 ring-[#0ED3C5]/45'
                        : ''
                  }`}
                >
                  <button
                    type="button"
                    onClick={() => onSelectTrack(t.id)}
                    className="flex w-full items-center justify-between gap-2 p-3 text-left"
                  >
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-1.5">
                        <span className="hud-text-shadow truncate text-[13px] sm:text-sm font-extrabold text-white">
                          {t.name}
                        </span>
                        <span className="shrink-0 rounded-full bg-[#0ED3C5]/20 px-2 py-0.5 font-mono text-xs font-extrabold tabular-nums text-cyan-200">
                          {Math.round(t.affinityScore)}%
                        </span>
                        {isManuallyLocked && (
                          <span className="text-xs font-extrabold text-amber-300">已锁定</span>
                        )}
                      </div>
                      <p className="mt-0.5 truncate text-xs font-bold text-slate-200">
                        {t.liveReason || t.skillPriorityNote}
                      </p>
                    </div>
                  </button>

                  {/* Track Core 3 Items Strip (always visible on every track card) */}
                  {trackCoreItems.length > 0 && (
                    <div
                      data-testid={`track-core-items-${t.id}`}
                      className="border-t border-white/15 bg-black/30 px-3 py-2"
                    >
                      <div className="mb-1.5 text-xs font-extrabold text-amber-200">
                        流派核心出装
                      </div>
                      <div className="grid grid-cols-3 gap-1.5">
                        {trackCoreItems.map((item) => (
                          <div
                            key={item.id}
                            className="flex items-center gap-1.5 rounded-lg border border-white/15 bg-white/[0.06] px-1.5 py-1"
                          >
                            <ItemIcon
                              itemId={item.id}
                              name={item.name}
                              iconUrl={item.iconUrl}
                              className="h-6 w-6 rounded border border-amber-300/60"
                            />
                            <span className="truncate text-xs font-bold text-white">
                              {item.name}
                            </span>
                          </div>
                        ))}
                      </div>
                    </div>
                  )}

                  {active && targetAugs.length > 0 && (
                    <div className="border-t border-white/15 bg-black/25 px-3 py-2">
                      <div className="mb-1.5 text-xs font-bold text-slate-200">
                        本流派目标海克斯（悬停/点击看效果）
                      </div>
                      <div className="flex flex-wrap gap-1.5">
                        {targetAugs.map((aug) => {
                          const owned = ownedAugmentIds.has(aug.id);
                          const isSelected = selectedTargetAugId === aug.id;
                          return (
                            <div key={aug.id} className="hx-aug-tooltip-wrap">
                              <button
                                type="button"
                                onClick={() =>
                                  setSelectedTargetAugId((prev) =>
                                    prev === aug.id ? null : aug.id,
                                  )
                                }
                                className={`inline-flex items-center gap-1 rounded-lg border py-0.5 pr-2 pl-1 text-xs font-bold transition ${rarityChipStyle(
                                  aug.rarity,
                                  owned,
                                )} ${isSelected ? 'ring-1 ring-[#0ED3C5]' : ''}`}
                              >
                                <AugmentIconThumb
                                  src={aug.iconUrl}
                                  name={aug.name}
                                  rarity={aug.rarity}
                                  size="xs"
                                />
                                {owned && <Check className="h-3 w-3 text-emerald-300" />}
                                <span>{aug.name}</span>
                              </button>
                              {aug.desc && (
                                <div className="hx-aug-tooltip" role="tooltip">
                                  <div className="mb-0.5 font-bold text-[#9DF7F0]">{aug.name}</div>
                                  <div>{aug.desc}</div>
                                </div>
                              )}
                            </div>
                          );
                        })}
                      </div>
                      {(() => {
                        const inspected = targetAugs.find((a) => a.id === selectedTargetAugId);
                        if (!inspected?.desc) return null;
                        return (
                          <div className="mt-1.5 rounded-lg border border-[#0ED3C5]/40 bg-black/45 px-2.5 py-1.5 text-xs leading-snug text-slate-100">
                            <span className="font-bold text-cyan-200">{inspected.name}：</span>
                            {inspected.desc}
                          </div>
                        );
                      })()}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </aside>
  );
}
