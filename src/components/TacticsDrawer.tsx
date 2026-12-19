import {
  AlertTriangle,
  Check,
  ChevronDown,
  ChevronUp,
  Clock,
  Coins,
  Cpu,
  Crosshair,
  Flame,
  Footprints,
  Gem,
  GripHorizontal,
  Heart,
  Lock,
  MousePointerClick,
  Pin,
  Plus,
  Radar,
  RotateCcw,
  Search,
  ShieldAlert,
  ShoppingBag,
  Sparkles,
  Swords,
  Type,
  Zap,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { filterAugments, filterHeroes, type RarityFilter } from '../bridge/catalogHelpers';
import type { UiScale } from '../hooks/useUiScale';
import type {
  AugmentRarity,
  CatalogSnapshot,
  HeartsteelAdviceView,
  RatingBand,
  SessionProjection,
} from '../types/session';
import { formatRatePct, formatSignedRatePct } from '../utils/format';
import { GameAvatar } from './GameIcons';

type HeroRolePill = 'all' | 't1' | 'ad' | 'ap' | 'hybrid_tank';

const HERO_ROLE_PILLS: Array<{ id: HeroRolePill; label: string }> = [
  { id: 'all', label: '全部' },
  { id: 't1', label: 'T1' },
  { id: 'ad', label: 'AD' },
  { id: 'ap', label: 'AP' },
  { id: 'hybrid_tank', label: '双修/坦' },
];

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
  { tag: 'heavy_heal', label: '毒奶回血', icon: 'heal' },
  { tag: 'tank_stack', label: '巨肉叠钢', icon: 'tank' },
  { tag: 'dive_burst', label: '冲脸秒人', icon: 'dive' },
];

interface TacticsDrawerProps {
  projection: SessionProjection;
  catalog: CatalogSnapshot;
  collapsed?: boolean;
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

function heartsteelTheme(verdict: HeartsteelAdviceView['verdict']): {
  badge: string;
  dot: string;
  shortLabel: string;
} {
  switch (verdict) {
    case 'strong_buy':
      return {
        badge: 'border-emerald-400/50 bg-emerald-500/15 text-emerald-200',
        dot: 'bg-emerald-400',
        shortLabel: '推荐出',
      };
    case 'situational':
      return {
        badge: 'border-amber-400/50 bg-amber-500/15 text-amber-200',
        dot: 'bg-amber-400',
        shortLabel: '观望',
      };
    case 'trap_avoid':
      return {
        badge: 'border-rose-500/55 bg-rose-500/15 text-rose-200',
        dot: 'bg-rose-400',
        shortLabel: '避坑',
      };
    default:
      return {
        badge: 'border-white/10 bg-white/[0.06] text-slate-300',
        dot: 'bg-slate-400',
        shortLabel: '待评估',
      };
  }
}

function rarityChipStyle(rarity: AugmentRarity, owned: boolean): string {
  if (owned) {
    return 'border-emerald-400/70 bg-emerald-500/20 text-emerald-100';
  }
  switch (rarity) {
    case 'prismatic':
      return 'border-fuchsia-400/45 bg-fuchsia-500/10 text-fuchsia-100';
    case 'gold':
      return 'border-amber-400/45 bg-amber-500/10 text-amber-100';
    default:
      return 'border-slate-400/30 bg-white/[0.04] text-slate-200';
  }
}

function damageBadgeShort(profile: 'AD' | 'AP' | 'Hybrid' | 'Tank'): { label: string; cls: string } {
  switch (profile) {
    case 'AD':
      return { label: 'AD', cls: 'bg-orange-500/25 text-orange-200 border-orange-400/40' };
    case 'AP':
      return { label: 'AP', cls: 'bg-sky-500/25 text-sky-200 border-sky-400/40' };
    case 'Tank':
      return { label: '坦', cls: 'bg-emerald-500/25 text-emerald-200 border-emerald-400/40' };
    default:
      return { label: '双', cls: 'bg-violet-500/25 text-violet-200 border-violet-400/40' };
  }
}

function coreSlotTag(idx: number): string {
  if (idx === 0) return '过渡首件';
  if (idx === 1) return '核心 #2';
  return `核心 #${idx + 1}`;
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
  onToggleCollapse,
  onTogglePin,
  onNudgeDrawerOffset,
  onSelectHero,
  onSetBand,
  onSelectTrack,
  onLockAugment,
  onRemoveAugment,
  onReplaceLastAugment,
  onToggleOwnedItem,
  onSetEnemyMeleeCount,
  onToggleThreatTag,
  onToggleInteractive,
  uiScale = '115',
  onCycleUiScale,
  compactOverlay = false,
}: TacticsDrawerProps) {
  const { state, plan, ui, champSelect } = projection;
  const [heroPickerOpen, setHeroPickerOpen] = useState(false);
  const [heroQuery, setHeroQuery] = useState('');
  const [heroRolePill, setHeroRolePill] = useState<HeroRolePill>('all');
  const [augPickerOpen, setAugPickerOpen] = useState(false);
  const [augQuery, setAugQuery] = useState('');
  const [augRarityPill, setAugRarityPill] = useState<RarityFilter>('all');
  const [showAllTracks, setShowAllTracks] = useState(false);
  const [selectedTargetAugId, setSelectedTargetAugId] = useState<string | null>(null);
  const dragLastEmitRef = useRef(0);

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

  const filteredHeroes = useMemo(() => {
    const roleFiltered =
      heroRolePill === 'all'
        ? catalog.heroes
        : catalog.heroes.filter((h) => {
            if (heroRolePill === 't1') return h.tier === 1;
            if (heroRolePill === 'ad') return h.damageProfile === 'AD';
            if (heroRolePill === 'ap') return h.damageProfile === 'AP';
            return h.damageProfile === 'Hybrid' || h.damageProfile === 'Tank';
          });
    return filterHeroes(roleFiltered, heroQuery, 200);
  }, [catalog.heroes, heroQuery, heroRolePill]);

  const filteredAugments = useMemo(() => {
    return filterAugments(catalog.augments, ownedAugmentIds, augQuery, augRarityPill, 300);
  }, [catalog.augments, ownedAugmentIds, augQuery, augRarityPill]);

  const altCandidates = useMemo(() => {
    if (
      state.offeredAugments.length > 0 ||
      state.ownedAugments.length === 0 ||
      (state.lastOfferedAugments ?? []).length === 0
    ) {
      return [];
    }
    return (state.lastOfferedAugments ?? []).filter((a) => !ownedAugmentIds.has(a.id));
  }, [state.offeredAugments.length, state.ownedAugments.length, state.lastOfferedAugments, ownedAugmentIds]);

  const stageMax = Math.max(4, state.stage);
  const hsTheme = heartsteelTheme(plan.heartsteelAdvice.verdict);
  const dmgBadge = damageBadgeShort(plan.damageProfile);
  const hasOffset = (ui.drawerOffsetX ?? 0) !== 0 || (ui.drawerOffsetY ?? 0) !== 0;
  const bestScoredCard =
    plan.scoredCards.length > 0
      ? plan.scoredCards.reduce((best, c) => (c.score > best.score ? c : best), plan.scoredCards[0]!)
      : null;
  const isGrayscreen = state.board.isDead || ui.shopWindowMode === 'grayscreen';
  const showFountainOpening =
    ui.shopWindowMode === 'fountain' ||
    state.board.gameTimeSeconds < 95 ||
    state.board.ownedItems.length <= 2;
  const starterItems = plan.starterBuilds?.[0] ?? [];
  const bootsItems = (plan.recommendedBoots ?? []).slice(0, 2);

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
        className="hex-slide-in hx-glass-shell flex h-[42px] w-full cursor-pointer items-center justify-between gap-2 overflow-hidden rounded-full px-3 text-[#F3EFE6] transition hover:border-[#0ED3C5]/50"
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
              className="shrink-0 cursor-grab rounded-full p-0.5 text-slate-400 hover:bg-white/10 hover:text-white active:cursor-grabbing"
              title="按住拖动位置，双击重置"
              aria-label="拖动右侧面板位置"
            >
              <GripHorizontal className="h-3.5 w-3.5" />
            </button>
          )}
          <div className="relative h-6 w-6 shrink-0 rounded-full ring-1 ring-[#0ED3C5]/70">
            <img
              src={plan.heroIconUrl}
              alt={plan.heroName}
              className="h-6 w-6 rounded-full object-cover"
            />
            <span
              className={`absolute -right-0.5 -bottom-0.5 h-2 w-2 rounded-full ring-1 ring-[#070B13] ${hsTheme.dot}`}
            />
          </div>
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-1.5">
              <span className="truncate text-xs font-bold leading-none text-[#F3EFE6]">
                {plan.heroName}
              </span>
              <span className="truncate text-[10px] leading-none text-[#9DF7F0]/90">
                {plan.activeTrack ? plan.activeTrack.name : '智能最优'}
              </span>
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
      className={`hex-slide-in hx-glass-shell relative w-full rounded-2xl text-[#F3EFE6] ${
        compactOverlay
          ? 'flex max-h-[calc(100vh-8px)] flex-col overflow-hidden'
          : 'w-[396px] overflow-visible'
      }`}
    >
      {/* Top Ambient Hairline */}
      <div className="hx-glass-shell-hairline h-[1.5px] w-full shrink-0" />

      {/* Top Command Bar (Sticky Glass Header) */}
      <div className="shrink-0 border-b border-white/[0.07] px-3.5 pt-2 pb-2.5">
        {/* Centered Subtle Drag Grip */}
        {onNudgeDrawerOffset && (
          <div className="mb-1.5 flex justify-center">
            <button
              type="button"
              onMouseDown={handleDragStart}
              onDoubleClick={() => onNudgeDrawerOffset(0, 0, true)}
              className="flex h-3 w-12 cursor-grab items-center justify-center rounded-full text-white/25 transition hover:bg-white/[0.06] hover:text-white/60 active:cursor-grabbing"
              title="按住拖动位置，双击重置"
              aria-label="拖动右侧面板位置"
            >
              <GripHorizontal className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        <div className="flex items-center justify-between gap-2">
          {/* Hero Identity + Gold */}
          <div className="flex min-w-0 flex-1 items-center gap-2.5">
            <button
              type="button"
              onClick={() => setHeroPickerOpen((v) => !v)}
              className="group relative shrink-0"
              title="点击搜索切换英雄"
            >
              <img
                src={plan.heroIconUrl}
                alt={plan.heroName}
                className="h-9 w-9 rounded-xl border border-white/15 object-cover shadow-md transition group-hover:border-[#0ED3C5]/70"
              />
              <span
                className={`absolute -right-1 -bottom-1 rounded-md border px-1 py-0 text-[9px] font-extrabold leading-tight ${dmgBadge.cls}`}
              >
                {dmgBadge.label}
              </span>
            </button>

            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => setHeroPickerOpen((v) => !v)}
                  className="truncate text-sm font-bold text-[#F3EFE6] transition hover:text-[#0ED3C5]"
                >
                  {plan.heroName}
                </button>
                <span className="inline-flex shrink-0 items-center gap-0.5 rounded-full border border-amber-400/30 bg-amber-500/10 px-1.5 py-0.5 font-mono text-[11px] font-bold tabular-nums text-[#F0D598]">
                  {state.board.currentGold}G
                </span>
              </div>
              <div className="mt-0.5 flex items-center gap-1.5 text-[11px] tabular-nums text-slate-400">
                <span>胜率 {formatRatePct(plan.heroBaseWinRate)}</span>
                {hasOffset && onNudgeDrawerOffset && (
                  <button
                    type="button"
                    onClick={() => onNudgeDrawerOffset(0, 0, true)}
                    className="inline-flex items-center gap-0.5 text-amber-300 hover:underline"
                    title="恢复右侧面板默认位置"
                  >
                    <RotateCcw className="h-2.5 w-2.5" />
                    复位
                  </button>
                )}
              </div>
            </div>
          </div>

          {/* Unified Segmented Pill Controls */}
          <div className="hx-pill-seg flex shrink-0 items-center gap-0.5">
            <button
              type="button"
              onClick={() => onSetBand(state.band === 'all' ? 'top' : 'all')}
              className="rounded-md px-2 py-1 text-[11px] font-semibold text-slate-200 transition hover:bg-white/[0.08] hover:text-white"
              title="切换全服 / 高分胜率样本"
            >
              {state.band === 'top' ? '高分' : '全服'}
            </button>

            {onCycleUiScale && (
              <button
                type="button"
                onClick={onCycleUiScale}
                className="inline-flex items-center gap-0.5 rounded-md px-1.5 py-1 text-[11px] font-semibold text-[#9DF7F0] transition hover:bg-white/[0.08]"
                title={`切换 UI 字号（当前 ${uiScale}%）`}
              >
                <Type className="h-3 w-3" />
                A+
              </button>
            )}

            {onTogglePin && (
              <button
                type="button"
                onClick={onTogglePin}
                className={`inline-flex items-center gap-0.5 rounded-md px-2 py-1 text-[11px] font-bold transition ${
                  ui.drawerPinned
                    ? 'bg-[#0ED3C5]/20 text-[#9DF7F0]'
                    : 'text-slate-300 hover:bg-white/[0.08] hover:text-white'
                }`}
                title={
                  ui.drawerPinned
                    ? '已钉住：选牌后保持展开'
                    : '默认选完牌自动收起（点击钉住保持常驻）'
                }
              >
                <Pin className="h-3 w-3" />
                {ui.drawerPinned ? '已钉住' : '钉住'}
              </button>
            )}

            {!compactOverlay && onToggleInteractive && (
              <button
                type="button"
                onClick={onToggleInteractive}
                className={`rounded-md p-1 transition ${
                  ui.overlayInteractive
                    ? 'bg-emerald-500/20 text-emerald-200'
                    : 'text-slate-400 hover:bg-white/[0.08]'
                }`}
                title="切换悬浮窗可点击 / 鼠标穿透"
              >
                {ui.overlayInteractive ? (
                  <MousePointerClick className="h-3.5 w-3.5" />
                ) : (
                  <Lock className="h-3.5 w-3.5" />
                )}
              </button>
            )}

            {onToggleCollapse && (
              <button
                type="button"
                onClick={onToggleCollapse}
                className="inline-flex items-center gap-0.5 rounded-md bg-[#0ED3C5]/15 px-2 py-1 text-[11px] font-bold text-[#9DF7F0] transition hover:bg-[#0ED3C5]/30"
                title="收起为右上角紧凑胶囊"
              >
                <ChevronUp className="h-3 w-3" />
                收起
              </button>
            )}
          </div>
        </div>
      </div>

      {/* Grayscreen Respawn Countdown & Auto-Hide Banner */}
      {isGrayscreen && (
        <div
          data-testid="grayscreen-respawn-banner"
          className="hex-pulse-amber flex shrink-0 items-center justify-between gap-2 border-b border-amber-400/45 bg-gradient-to-r from-amber-500/20 via-[#0ED3C5]/15 to-amber-500/20 px-3.5 py-1.5 text-[11px] font-bold text-amber-100"
        >
          <span className="inline-flex items-center gap-1.5 truncate">
            <Clock className="h-3.5 w-3.5 shrink-0 text-amber-300" />
            <span>
              灰屏买装窗 · 复活 {Math.ceil(state.board.respawnTimer ?? 0)}s（复活后自动隐身）
            </span>
          </span>
          <span className="shrink-0 font-mono text-[11px] tabular-nums text-[#F0D598]">
            {state.board.currentGold}G
          </span>
        </div>
      )}

      {/* Searchable Hero Picker Popover */}
      {heroPickerOpen && (
        <div className="hx-glass-shell absolute top-16 right-3 left-3 z-30 rounded-2xl p-3">
          <div className="mb-2 flex items-center gap-2 rounded-xl border border-white/10 bg-black/40 px-2.5 py-1.5">
            <Search className="h-3.5 w-3.5 text-slate-400" />
            <input
              type="text"
              value={heroQuery}
              onChange={(e) => setHeroQuery(e.target.value)}
              placeholder="搜中文名 / 俗称 / slug..."
              className="w-full bg-transparent text-xs text-white outline-none placeholder:text-slate-500"
              autoFocus
            />
          </div>
          <div className="mb-2 flex flex-wrap gap-1">
            {HERO_ROLE_PILLS.map((pill) => (
              <button
                key={pill.id}
                type="button"
                onClick={() => setHeroRolePill(pill.id)}
                className={`rounded-lg px-2 py-1 text-[11px] font-semibold transition ${
                  heroRolePill === pill.id
                    ? 'bg-[#0ED3C5]/20 text-[#9DF7F0]'
                    : 'bg-white/[0.04] text-slate-400 hover:text-white'
                }`}
              >
                {pill.label}
              </button>
            ))}
          </div>
          <div className="grid max-h-56 grid-cols-2 gap-1.5 overflow-y-auto pr-1">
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
                    ? 'border-[#0ED3C5]/60 bg-[#0ED3C5]/15 text-white'
                    : 'border-white/[0.06] bg-white/[0.03] text-slate-200 hover:border-white/15'
                }`}
              >
                <GameAvatar src={h.iconUrl} name={h.name} size="xs" />
                <div className="min-w-0 flex-1">
                  <div className="truncate font-bold">{h.name}</div>
                  <div className="truncate text-[10px] text-slate-400">{h.slug}</div>
                </div>
              </button>
            ))}
          </div>
        </div>
      )}

      {/* Scrollable Body: Breathable Glass Modules */}
      <div
        className={`flex flex-col gap-3 p-3.5 text-xs ${
          compactOverlay ? 'flex-1 overflow-y-auto overscroll-contain' : ''
        }`}
      >
        {/* LCU Champ Select 60s Bench Radar */}
        {champSelect?.active && (
          <section
            data-testid="champ-select-bench-radar"
            className="hx-card border-[#0ED3C5]/45 bg-gradient-to-br from-[#0ED3C5]/10 via-[#0B1220]/90 to-[#F0D598]/10 p-3"
          >
            <div className="mb-2 flex items-center justify-between gap-2">
              <span className="inline-flex items-center gap-1.5 text-xs font-bold text-[#F3EFE6]">
                <Radar className="h-3.5 w-3.5 text-[#0ED3C5]" />
                选人备战席胜率雷达
              </span>
              <span className="inline-flex items-center gap-1 rounded-full border border-[#0ED3C5]/40 bg-[#0ED3C5]/15 px-2 py-0.5 font-mono text-[10px] font-bold tabular-nums text-[#9DF7F0]">
                <Clock className="h-2.5 w-2.5" />
                {Math.max(0, Math.ceil(champSelect.timeLeftSec))}s
              </span>
            </div>

            {champSelect.swapAdvice && (
              <div
                className={`mb-2 rounded-xl border px-2.5 py-1.5 text-[11px] font-semibold leading-snug ${
                  champSelect.bestSwapHeroId
                    ? 'border-emerald-400/55 bg-gradient-to-r from-emerald-500/20 to-amber-500/15 text-emerald-100'
                    : 'border-white/10 bg-black/30 text-slate-300'
                }`}
              >
                {champSelect.swapAdvice}
              </div>
            )}

            {champSelect.currentHero && (
              <div className="mb-2 flex items-center justify-between gap-2 rounded-xl border border-white/10 bg-black/30 px-2.5 py-1.5">
                <div className="flex min-w-0 items-center gap-2">
                  <GameAvatar
                    src={champSelect.currentHero.iconUrl}
                    name={champSelect.currentHero.name}
                    size="xs"
                    rounded="full"
                  />
                  <span className="truncate text-[11px] font-bold text-[#F3EFE6]">
                    当前：{champSelect.currentHero.name}
                  </span>
                </div>
                <span className="shrink-0 font-mono text-[11px] font-bold tabular-nums text-[#9DF7F0]">
                  {formatRatePct(champSelect.currentHero.winRate)}
                </span>
              </div>
            )}

            {champSelect.benchHeroes.length > 0 && (
              <div className="flex flex-col gap-1.5">
                {champSelect.benchHeroes.map((hero) => {
                  const isBestSwap = champSelect.bestSwapHeroId === hero.heroId;
                  return (
                    <button
                      key={hero.heroId}
                      type="button"
                      onClick={() => onSelectHero(hero.heroId)}
                      className={`flex items-center justify-between gap-2 rounded-xl border px-2 py-1.5 text-left transition ${
                        isBestSwap
                          ? 'border-emerald-400/60 bg-emerald-500/15 text-white hover:bg-emerald-500/25'
                          : 'border-white/[0.07] bg-white/[0.03] text-slate-200 hover:border-[#0ED3C5]/50 hover:bg-white/[0.06]'
                      }`}
                    >
                      <div className="flex min-w-0 items-center gap-2">
                        <GameAvatar src={hero.iconUrl} name={hero.name} size="xs" />
                        <span className="truncate text-[11px] font-bold">{hero.name}</span>
                        {(hero.tier === 1 || hero.tier === 2) && (
                          <span
                            className={`shrink-0 rounded px-1 py-0 font-mono text-[9px] font-extrabold ${
                              hero.tier === 1
                                ? 'bg-amber-500/25 text-amber-200'
                                : 'bg-sky-500/25 text-sky-200'
                            }`}
                          >
                            T{hero.tier}
                          </span>
                        )}
                      </div>
                      <div className="flex shrink-0 items-center gap-1.5 font-mono text-[11px] tabular-nums">
                        <span className="font-bold text-[#F3EFE6]">
                          {formatRatePct(hero.winRate)}
                        </span>
                        <span
                          className={`font-extrabold ${
                            hero.deltaVsCurrent >= 0 ? 'text-emerald-300' : 'text-rose-300'
                          }`}
                        >
                          {formatSignedRatePct(hero.deltaVsCurrent)}
                        </span>
                      </div>
                    </button>
                  );
                })}
              </div>
            )}
          </section>
        )}

        {/* Module 1 · 已拿海克斯 & 敌方威胁秒选 */}
        <section className="hx-card p-3">
          <div className="mb-2 flex items-center justify-between gap-2">
            <div className="flex items-center gap-1">
              {Array.from({ length: stageMax }, (_, i) => i + 1).map((s) => (
                <span
                  key={s}
                  className={`rounded-md px-1.5 py-0.5 font-mono text-[10px] font-bold tabular-nums ${
                    s === state.stage
                      ? 'bg-[#0ED3C5] text-[#05101C]'
                      : s < state.stage
                        ? 'bg-white/15 text-[#F3EFE6]'
                        : 'bg-white/[0.04] text-slate-500'
                  }`}
                >
                  S{s}
                </span>
              ))}
            </div>

            <div className="flex items-center gap-1.5">
              {state.ownedAugments.length >= 2 && (
                <button
                  type="button"
                  onClick={() => {
                    state.ownedAugments.forEach((aug) => onRemoveAugment(aug.id));
                  }}
                  title="清空全部已选海克斯重新录入"
                  className="rounded-lg border border-rose-500/35 bg-rose-500/10 px-2 py-0.5 text-[11px] font-semibold text-rose-200 transition hover:bg-rose-500/25"
                >
                  清空
                </button>
              )}
              <button
                type="button"
                onClick={() => setAugPickerOpen((v) => !v)}
                className="inline-flex items-center gap-1 rounded-lg border border-[#0ED3C5]/35 bg-[#0ED3C5]/10 px-2 py-0.5 text-[11px] font-semibold text-[#9DF7F0] transition hover:bg-[#0ED3C5]/20"
              >
                <Plus className="h-3 w-3" />
                补录
              </button>
            </div>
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
                  <span className="max-w-[116px] truncate">{aug.name}</span>
                  <button
                    type="button"
                    onClick={() => onRemoveAugment(aug.id)}
                    title="点击移除此海克斯"
                    aria-label={`移除 ${aug.name}`}
                    className="ml-0.5 inline-flex items-center justify-center rounded border border-white/15 bg-black/30 px-1.5 py-0.5 text-xs font-extrabold leading-none text-white/85 transition hover:border-rose-400 hover:bg-rose-500/85 hover:text-white"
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
            <div className="text-[11px] text-slate-400">
              尚未锁定海克斯，选牌或点击右上角「补录」
            </div>
          )}

          {onReplaceLastAugment && altCandidates.length > 0 && (
            <div className="mt-2 flex flex-wrap items-center gap-1.5 rounded-xl border border-amber-400/30 bg-amber-500/10 px-2.5 py-1.5 text-[11px]">
              <span className="inline-flex items-center gap-1 font-semibold text-amber-200">
                <RotateCcw className="h-3 w-3" />
                识别有误？点此一键改选本轮其它卡：
              </span>
              {altCandidates.map((alt) => (
                <button
                  key={alt.id}
                  type="button"
                  onClick={() => onReplaceLastAugment(alt.id)}
                  title={`将最后一张已选海克斯替换为「${alt.name}」`}
                  className="rounded-md border border-[#0ED3C5]/50 bg-[#0ED3C5]/15 px-2 py-0.5 font-bold text-[#9DF7F0] transition hover:bg-[#0ED3C5]/30"
                >
                  ⇄ {alt.name}
                </button>
              ))}
            </div>
          )}

          {augPickerOpen && (
            <div className="mt-2 rounded-xl border border-white/10 bg-black/40 p-2.5">
              <input
                type="text"
                value={augQuery}
                onChange={(e) => setAugQuery(e.target.value)}
                placeholder="搜索海克斯名称补录..."
                className="mb-2 w-full rounded-lg border border-white/10 bg-white/[0.04] px-2.5 py-1.5 text-xs text-white outline-none"
              />
              <div className="mb-2 flex flex-wrap gap-1">
                {AUG_RARITY_PILLS.map((pill) => (
                  <button
                    key={pill.id}
                    type="button"
                    onClick={() => setAugRarityPill(pill.id)}
                    className={`rounded-md px-2 py-0.5 text-[11px] font-semibold transition ${
                      augRarityPill === pill.id
                        ? 'bg-[#0ED3C5]/20 text-[#9DF7F0]'
                        : 'bg-white/[0.04] text-slate-400 hover:text-white'
                    }`}
                  >
                    {pill.label}
                  </button>
                ))}
              </div>
              <div className="flex max-h-44 flex-wrap gap-1.5 overflow-y-auto pr-0.5">
                {filteredAugments.map((a) => (
                  <button
                    key={a.id}
                    type="button"
                    onClick={() => {
                      onLockAugment(a.id);
                      setAugPickerOpen(false);
                      setAugQuery('');
                    }}
                    className="rounded-lg border border-white/10 bg-white/[0.04] px-2 py-1 text-[11px] font-medium text-slate-200 hover:border-[#0ED3C5]/60 hover:text-white"
                  >
                    + {a.name}
                  </button>
                ))}
              </div>
            </div>
          )}

          {/* 双向克制 · 敌方恶心套路开关 */}
          <div className="mt-2.5 border-t border-white/[0.06] pt-2.5">
            <div className="mb-1.5 flex items-center justify-between text-[11px] text-slate-400">
              <span className="inline-flex items-center gap-1 font-semibold text-slate-300">
                <Crosshair className="h-3 w-3 text-rose-400" />
                敌方威胁秒选
              </span>
              <span className="text-[10px]">联动海克斯 + 克制装</span>
            </div>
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
                        ? 'border-rose-400/70 bg-gradient-to-r from-rose-500/25 to-amber-500/20 text-rose-100 shadow-[0_0_12px_rgba(244,63,94,0.22)]'
                        : 'border-white/[0.07] bg-white/[0.03] text-slate-300 hover:border-white/15 hover:text-white'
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
          </div>
        </section>

        {/* Module 2 · 流派引擎 & 本流派目标海克斯蓝图 */}
        <section className="flex flex-col gap-2">
          <div className="flex items-center justify-between px-0.5">
            <span className="inline-flex items-center gap-1.5 text-xs font-bold text-[#F3EFE6]">
              <Sparkles className="h-3.5 w-3.5 text-[#0ED3C5]" />
              流派引擎
            </span>
            {plan.buildPhaseLabel && (
              <span className="rounded-full border border-[#0ED3C5]/30 bg-[#0ED3C5]/10 px-2 py-0.5 text-[10px] font-semibold text-[#9DF7F0]">
                {plan.buildPhaseLabel}
              </span>
            )}
          </div>

          {/* Primary Card: 智能最优 · 实时动态 */}
          <button
            type="button"
            onClick={() => onSelectTrack(null)}
            className={`hx-card flex flex-col gap-1 p-2.5 text-left ${
              state.selectedTrackId === null ? 'hx-card-active' : ''
            }`}
          >
            <div className="flex items-center justify-between gap-2">
              <span className="inline-flex items-center gap-1.5 text-xs font-bold text-[#9DF7F0]">
                <Cpu className="h-3.5 w-3.5 text-[#0ED3C5]" />
                智能最优 · 实时动态
              </span>
              {state.selectedTrackId === null && plan.activeTrack && (
                <span className="rounded-full bg-[#0ED3C5]/20 px-2 py-0.5 font-mono text-[11px] font-bold tabular-nums text-[#9DF7F0]">
                  {Math.round(plan.activeTrack.affinityScore)}%
                </span>
              )}
            </div>
            <p className="truncate text-[11px] text-slate-300">
              {state.selectedTrackId !== null
                ? '已手动锁定流派 · 点此切回智能最优动态跟随'
                : plan.activeTrack
                  ? `当前指向：${plan.activeTrack.name} · ${plan.activeTrack.liveReason}`
                  : '实时评估当前英雄最优流派'}
            </p>
          </button>

          {/* Top 3 Tracks List */}
          {(showAllTracks ? plan.recommendedTracks : plan.recommendedTracks.slice(0, 3)).map((t) => {
            const isManuallyLocked = state.selectedTrackId === t.id;
            const active =
              isManuallyLocked || (state.selectedTrackId === null && plan.activeTrack?.id === t.id);
            const targetAugs = t.targetAugments ?? [];
            return (
              <div
                key={t.id}
                className={`hx-card overflow-hidden ${
                  isManuallyLocked
                    ? 'border-[#F0D598]/60 bg-gradient-to-br from-[#F0D598]/12 to-transparent'
                    : active
                      ? 'hx-card-active'
                      : ''
                }`}
              >
                <button
                  type="button"
                  onClick={() => onSelectTrack(t.id)}
                  className="flex w-full items-center justify-between gap-2 p-2.5 text-left"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5">
                      <span className="truncate text-xs font-bold text-[#F3EFE6]">{t.name}</span>
                      <span className="shrink-0 rounded-full bg-white/[0.08] px-1.5 py-0.5 font-mono text-[10px] font-bold tabular-nums text-[#9DF7F0]">
                        {Math.round(t.affinityScore)}%
                      </span>
                    </div>
                    {isManuallyLocked && (
                      <p className="mt-0.5 inline-flex items-center gap-1 text-[10px] font-semibold text-[#F0D598]">
                        <Pin className="h-2.5 w-2.5" />
                        已手动锁定此流派
                      </p>
                    )}
                    <p className="mt-0.5 truncate text-[11px] text-slate-400">
                      {t.liveReason || t.skillPriorityNote}
                    </p>
                  </div>

                  {t.coreItemPreviews.length > 0 && (
                    <div className="flex shrink-0 items-center gap-1">
                      {t.coreItemPreviews.slice(0, 3).map((item) => (
                        <img
                          key={item.id}
                          src={item.iconUrl}
                          alt={item.name}
                          className="h-6 w-6 rounded-md border border-white/10 object-cover"
                        />
                      ))}
                    </div>
                  )}
                </button>

                {/* Target Hex Blueprint Row (expanded when active or manually selected) */}
                {active && targetAugs.length > 0 && (
                  <div className="border-t border-white/[0.06] bg-black/25 px-2.5 py-2">
                    <div className="mb-1.5 flex items-center justify-between text-[10px] font-semibold tracking-wide text-slate-400">
                      <span>本流派必拿 / 联动海克斯</span>
                      <span>悬停或点击看数值</span>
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
                                setSelectedTargetAugId((prev) => (prev === aug.id ? null : aug.id))
                              }
                              className={`inline-flex items-center gap-1 rounded-lg border py-0.5 pr-1.5 pl-1 text-[10px] font-semibold transition ${rarityChipStyle(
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
                              {owned && <Check className="h-2.5 w-2.5 text-emerald-300" />}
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
                        <div className="mt-1.5 rounded-lg border border-[#0ED3C5]/30 bg-black/45 px-2 py-1.5 text-[11px] leading-snug text-slate-200">
                          <span className="font-bold text-[#9DF7F0]">{inspected.name}：</span>
                          {inspected.desc}
                        </div>
                      );
                    })()}
                  </div>
                )}
              </div>
            );
          })}

          {plan.recommendedTracks.length > 3 && (
            <button
              type="button"
              onClick={() => setShowAllTracks((v) => !v)}
              className="rounded-xl border border-white/[0.06] bg-white/[0.02] py-1.5 text-center text-[11px] font-semibold text-slate-400 transition hover:border-white/15 hover:text-white"
            >
              {showAllTracks
                ? '收起更多流派'
                : `更多流派 (+${plan.recommendedTracks.length - 3})`}
            </button>
          )}

          {bestScoredCard && (
            <div className="flex flex-col gap-1.5 rounded-xl border border-[#0ED3C5]/30 bg-[#0ED3C5]/10 px-2.5 py-2 text-[11px] font-medium text-[#9DF7F0]">
              <div className="flex items-center gap-1.5">
                <AugmentIconThumb
                  src={bestScoredCard.iconUrl}
                  name={bestScoredCard.name}
                  rarity={bestScoredCard.rarity}
                  size="xs"
                />
                <Zap className="h-3.5 w-3.5 shrink-0 text-[#0ED3C5]" />
                <span className="truncate">
                  当前 {plan.scoredCards.length} 张候选海克斯评分已按「
                  {plan.activeTrack ? plan.activeTrack.name : '智能最优'}」实时重算（首推：
                  {bestScoredCard.name} {bestScoredCard.score}分）
                </span>
              </div>
              {bestScoredCard.desc && (
                <p className="line-clamp-2 text-[10px] leading-snug text-slate-300">
                  {bestScoredCard.desc}
                </p>
              )}
            </div>
          )}
        </section>

        {/* Module 3 · 动态出装路线 & 泉水立购 */}
        <section className="hx-card p-3">
          <div className="mb-2 flex items-center justify-between gap-2">
            <span className="inline-flex items-center gap-1.5 text-xs font-bold text-[#F3EFE6]">
              <Swords className="h-3.5 w-3.5 text-[#F0D598]" />
              动态出装路线
            </span>
            <span className="rounded-md bg-white/[0.06] px-2 py-0.5 font-mono text-[10px] font-bold text-[#9DF7F0]">
              加点 {plan.skillOrder}
            </span>
          </div>

          {/* Grayscreen Promoted Shopping Brief */}
          {isGrayscreen && (
            <div
              data-testid="grayscreen-shopping-brief"
              className="hex-pulse-amber mb-2.5 rounded-xl border border-amber-400/65 bg-amber-500/15 p-2.5"
            >
              <div className="mb-1.5 flex items-center justify-between text-[11px]">
                <span className="inline-flex items-center gap-1 font-extrabold text-amber-200">
                  <ShoppingBag className="h-3.5 w-3.5 text-amber-300" />
                  当前阵亡立刻补件
                </span>
                <span className="inline-flex items-center gap-1 font-mono font-bold tabular-nums text-[#F0D598]">
                  <Coins className="h-3 w-3" />
                  {state.board.currentGold}G
                </span>
              </div>

              {plan.shoppingPlan.immediateBuys.length > 0 && (
                <div className="mb-1.5 flex flex-wrap gap-1.5">
                  {plan.shoppingPlan.immediateBuys.map((item) => (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => onToggleOwnedItem?.(item.id)}
                      className="inline-flex items-center gap-1 rounded-lg border border-amber-400/45 bg-amber-500/20 px-2 py-0.5 text-[11px] font-semibold text-amber-100 hover:bg-amber-500/30"
                    >
                      <img
                        src={item.iconUrl}
                        alt={item.name}
                        className="h-4 w-4 rounded object-cover"
                      />
                      <span>{item.name}</span>
                      <span className="font-mono text-[10px] text-[#F0D598]">{item.gold}G</span>
                    </button>
                  ))}
                </div>
              )}

              <p className="text-[11px] leading-snug text-amber-100/90">
                {plan.shoppingPlan.rationale}
              </p>
            </div>
          )}

          {/* Opening Fountain Starter Builds & Recommended Boots */}
          {showFountainOpening && (starterItems.length > 0 || bootsItems.length > 0) && (
            <div
              data-testid="fountain-starter-boots"
              className="mb-2.5 flex flex-col gap-2 rounded-xl border border-[#0ED3C5]/30 bg-black/30 p-2.5"
            >
              {starterItems.length > 0 && (
                <div>
                  <div className="mb-1 flex items-center justify-between text-[10px] font-bold text-[#9DF7F0]">
                    <span>海斗出门装</span>
                    <span className="font-mono tabular-nums text-[#F0D598]">
                      {starterItems.reduce((sum, i) => sum + i.gold, 0)}G
                    </span>
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    {starterItems.map((item) => {
                      const owned = ownedItemIds.has(item.id);
                      return (
                        <button
                          key={item.id}
                          type="button"
                          onClick={() => onToggleOwnedItem?.(item.id)}
                          className={`inline-flex items-center gap-1 rounded-lg border px-2 py-0.5 text-[11px] font-semibold transition ${
                            owned
                              ? 'border-emerald-400/60 bg-emerald-500/15 text-emerald-100'
                              : 'border-white/10 bg-white/[0.04] text-slate-100 hover:border-[#0ED3C5]/50'
                          }`}
                        >
                          <img
                            src={item.iconUrl}
                            alt={item.name}
                            className="h-4 w-4 rounded object-cover"
                          />
                          <span>{item.name}</span>
                          <span className="font-mono text-[10px] text-[#F0D598]">{item.gold}G</span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              )}

              {bootsItems.length > 0 && (
                <div className={starterItems.length > 0 ? 'border-t border-white/[0.06] pt-1.5' : ''}>
                  <div className="mb-1 inline-flex items-center gap-1 text-[10px] font-bold text-[#F0D598]">
                    <Footprints className="h-3 w-3 text-[#0ED3C5]" />
                    <span>本命鞋</span>
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    {bootsItems.map((boot) => {
                      const owned = ownedItemIds.has(boot.id);
                      return (
                        <button
                          key={boot.id}
                          type="button"
                          onClick={() => onToggleOwnedItem?.(boot.id)}
                          className={`inline-flex items-center gap-1 rounded-lg border px-2 py-0.5 text-[11px] font-semibold transition ${
                            owned
                              ? 'border-emerald-400/60 bg-emerald-500/15 text-emerald-100'
                              : 'border-[#F0D598]/30 bg-[#F0D598]/10 text-[#F3EFE6] hover:border-[#F0D598]/60'
                          }`}
                        >
                          <img
                            src={boot.iconUrl}
                            alt={boot.name}
                            className="h-4 w-4 rounded object-cover"
                          />
                          <span>{boot.name}</span>
                          <span className="font-mono text-[10px] text-[#F0D598]">{boot.gold}G</span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              )}
            </div>
          )}

          {plan.pivotReforgeHint && (
            <div className="mb-2.5 flex items-start gap-1.5 rounded-xl border border-amber-400/40 bg-amber-500/10 px-2.5 py-2 text-[11px] leading-snug text-amber-100">
              <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-300" />
              <span>{plan.pivotReforgeHint}</span>
            </div>
          )}

          {/* 3-Column Heroic Core Item Cards */}
          <div className="grid grid-cols-3 gap-2">
            {plan.coreItems.map((item, idx) => {
              const owned = ownedItemIds.has(item.id);
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onToggleOwnedItem?.(item.id)}
                  className={`relative flex flex-col items-center gap-1 rounded-xl border p-2 text-center transition ${
                    owned
                      ? 'border-emerald-400/70 bg-emerald-500/15 shadow-[0_0_14px_rgba(16,185,129,0.18)]'
                      : 'border-white/[0.07] bg-white/[0.025] hover:border-white/20'
                  }`}
                >
                  <span className="text-[9px] font-semibold tracking-wide text-slate-400">
                    {coreSlotTag(idx)}
                  </span>
                  {owned && (
                    <span className="absolute top-1.5 right-1.5 inline-flex h-4 w-4 items-center justify-center rounded-full bg-emerald-400 text-[#05101C]">
                      <Check className="h-2.5 w-2.5 stroke-[3]" />
                    </span>
                  )}
                  <img
                    src={item.iconUrl}
                    alt={item.name}
                    className="h-10 w-10 rounded-xl border border-white/15 object-cover shadow"
                  />
                  <span className="line-clamp-1 text-[11px] font-semibold text-[#F3EFE6]">
                    {item.name}
                  </span>
                  <span className="font-mono text-[10px] font-bold tabular-nums text-[#F0D598]">
                    {item.gold}G
                  </span>
                </button>
              );
            })}
          </div>

          {/* Mid-game compact 本命鞋 badge row */}
          {!showFountainOpening && bootsItems.length > 0 && (
            <div className="mt-2.5 flex flex-wrap items-center gap-1.5 border-t border-white/[0.06] pt-2">
              <span className="inline-flex items-center gap-0.5 text-[10px] font-semibold text-[#F0D598]">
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
                    className={`inline-flex items-center gap-1 rounded-lg border px-2 py-0.5 text-[11px] font-medium transition ${
                      owned
                        ? 'border-emerald-400/60 bg-emerald-500/15 text-emerald-100'
                        : 'border-[#F0D598]/25 bg-[#F0D598]/10 text-[#F3EFE6] hover:border-[#F0D598]/55'
                    }`}
                  >
                    <img
                      src={boot.iconUrl}
                      alt={boot.name}
                      className="h-4 w-4 rounded object-cover"
                    />
                    <span>{boot.name}</span>
                    {owned && <Check className="h-3 w-3 text-emerald-300" />}
                  </button>
                );
              })}
            </div>
          )}

          {/* 备选变阵装 */}
          {plan.flexItems.length > 0 && (
            <div className="mt-2.5 flex flex-wrap items-center gap-1.5 border-t border-white/[0.06] pt-2.5">
              <span className="text-[10px] font-semibold text-slate-400">备选</span>
              {plan.flexItems.map((item) => {
                const owned = ownedItemIds.has(item.id);
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => onToggleOwnedItem?.(item.id)}
                    className={`inline-flex items-center gap-1 rounded-lg border px-2 py-0.5 text-[11px] font-medium transition ${
                      owned
                        ? 'border-emerald-400/60 bg-emerald-500/15 text-emerald-100'
                        : 'border-white/[0.08] bg-white/[0.03] text-slate-200 hover:border-white/20'
                    }`}
                  >
                    <img
                      src={item.iconUrl}
                      alt={item.name}
                      className="h-4 w-4 rounded object-cover"
                    />
                    <span>{item.name}</span>
                    {owned && <Check className="h-3 w-3 text-emerald-300" />}
                  </button>
                );
              })}
            </div>
          )}

          {/* 泉水立购条 (non-grayscreen) */}
          {!isGrayscreen && (
            <div className="mt-2.5 rounded-xl border border-white/[0.06] bg-black/25 p-2.5">
              <div className="mb-1.5 flex items-center justify-between text-[11px]">
                <span className="inline-flex items-center gap-1 font-bold text-[#F0D598]">
                  <ShoppingBag className="h-3.5 w-3.5" />
                  泉水立购
                </span>
                <span className="inline-flex items-center gap-1 font-mono font-bold tabular-nums text-[#F0D598]">
                  <Coins className="h-3 w-3" />
                  {state.board.currentGold}G
                </span>
              </div>

              {plan.shoppingPlan.immediateBuys.length > 0 && (
                <div className="mb-1.5 flex flex-wrap gap-1.5">
                  {plan.shoppingPlan.immediateBuys.map((item) => (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => onToggleOwnedItem?.(item.id)}
                      className="inline-flex items-center gap-1 rounded-lg border border-amber-400/35 bg-amber-500/15 px-2 py-0.5 text-[11px] font-semibold text-amber-100 hover:bg-amber-500/25"
                    >
                      <img
                        src={item.iconUrl}
                        alt={item.name}
                        className="h-4 w-4 rounded object-cover"
                      />
                      <span>{item.name}</span>
                      <span className="font-mono text-[10px] text-[#F0D598]">{item.gold}G</span>
                    </button>
                  ))}
                </div>
              )}

              <p className="text-[11px] leading-snug text-slate-300">{plan.shoppingPlan.rationale}</p>
            </div>
          )}
        </section>

        {/* Counter Alerts */}
        {plan.counterAlerts.length > 0 && (
          <section className="flex flex-col gap-2">
            {plan.counterAlerts.map((alert) => (
              <div
                key={alert.id}
                className="rounded-2xl border border-rose-500/45 bg-rose-500/10 p-3"
              >
                <div className="mb-1 flex items-center gap-1.5 text-xs font-bold text-rose-200">
                  <AlertTriangle className="h-3.5 w-3.5 text-rose-400" />
                  {alert.badge}
                </div>
                <p className="mb-2 text-[11px] leading-snug text-rose-100/90">{alert.reason}</p>
                <div className="flex flex-wrap gap-1.5">
                  {alert.recommendedItems.map((item) => {
                    const owned = ownedItemIds.has(item.id);
                    return (
                      <button
                        key={item.id}
                        type="button"
                        onClick={() => onToggleOwnedItem?.(item.id)}
                        className={`inline-flex items-center gap-1 rounded-lg border px-2 py-0.5 text-[11px] font-semibold transition ${
                          owned
                            ? 'border-emerald-400/60 bg-emerald-500/20 text-emerald-100'
                            : 'border-rose-400/40 bg-rose-500/15 text-rose-100 hover:border-rose-300'
                        }`}
                      >
                        <img
                          src={item.iconUrl}
                          alt={item.name}
                          className="h-4 w-4 rounded object-cover"
                        />
                        <span>{item.name}</span>
                        {owned && <Check className="h-3 w-3 text-emerald-300" />}
                      </button>
                    );
                  })}
                </div>
              </div>
            ))}
          </section>
        )}

        {/* Module 4 · Compact Heartsteel / 敌方近战 Segmented Bar */}
        <section className="hx-card p-3">
          <div className="mb-2 flex items-center justify-between gap-2">
            <span className="inline-flex items-center gap-1.5 text-xs font-bold text-[#F3EFE6]">
              <Heart className="h-3.5 w-3.5 text-rose-400" />
              叠钢参谋 · 敌方近战
            </span>
            <span className={`rounded-full border px-2 py-0.5 text-[10px] font-bold ${hsTheme.badge}`}>
              {hsTheme.shortLabel}
            </span>
          </div>

          <div className="hx-pill-seg grid grid-cols-7 gap-0.5">
            {([0, 1, 2, 3, 4, 5] as const).map((cnt) => {
              const active = plan.heartsteelAdvice.enemyMeleeCount === cnt;
              return (
                <button
                  key={cnt}
                  type="button"
                  onClick={() => onSetEnemyMeleeCount?.(cnt)}
                  className={`rounded-md py-1 font-mono text-[11px] font-bold tabular-nums transition ${
                    active
                      ? cnt <= 1
                        ? 'bg-rose-500/30 text-rose-100'
                        : cnt === 2
                          ? 'bg-amber-500/30 text-amber-100'
                          : 'bg-emerald-500/30 text-emerald-100'
                      : 'text-slate-400 hover:bg-white/[0.06] hover:text-white'
                  }`}
                >
                  {cnt}
                </button>
              );
            })}
            <button
              type="button"
              onClick={() => onSetEnemyMeleeCount?.(null)}
              className={`rounded-md py-1 text-[10px] font-bold transition ${
                state.board.enemyMeleeOverride === null
                  ? 'bg-[#0ED3C5]/25 text-[#9DF7F0]'
                  : 'text-slate-400 hover:bg-white/[0.06] hover:text-white'
              }`}
            >
              自动
            </button>
          </div>
        </section>

        {ui.coachTip && (
          <div className="rounded-xl border border-[#0ED3C5]/25 bg-[#0ED3C5]/10 px-3 py-2 text-[11px] text-[#9DF7F0]">
            {ui.coachTip}
          </div>
        )}
      </div>

      {/* Sticky Footer Bar */}
      {onToggleCollapse && (
        <div className="flex shrink-0 items-center justify-between gap-2 border-t border-white/[0.07] bg-black/30 px-3.5 py-2">
          <span className="inline-flex items-center gap-1 truncate text-[11px] text-slate-400">
            <Pin className="h-3 w-3 shrink-0 text-[#0ED3C5]" />
            {ui.drawerPinned ? '已钉住（选牌后保持展开）' : '选牌后自动收起中'}
          </span>
          <button
            type="button"
            onClick={onToggleCollapse}
            className="inline-flex shrink-0 items-center gap-1 rounded-full border border-white/10 bg-white/[0.05] px-2.5 py-1 text-[11px] font-bold text-[#F3EFE6] transition hover:border-[#0ED3C5]/50 hover:text-[#9DF7F0]"
          >
            <ChevronUp className="h-3 w-3 shrink-0" />
            收起右侧面板
          </button>
        </div>
      )}
    </aside>
  );
}
