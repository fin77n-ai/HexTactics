import {
  AlertTriangle,
  Check,
  ChevronDown,
  ChevronUp,
  Coins,
  GripVertical,
  Heart,
  Lock,
  MousePointerClick,
  Pin,
  Plus,
  RotateCcw,
  Search,
  ShoppingBag,
  Sparkles,
  Swords,
  Type,
} from 'lucide-react';
import { useCallback, useMemo, useRef, useState } from 'react';
import { filterAugments, filterHeroes, type RarityFilter } from '../bridge/catalogHelpers';
import type { UiScale } from '../hooks/useUiScale';
import type {
  CatalogSnapshot,
  HeartsteelAdviceView,
  RatingBand,
  SessionProjection,
} from '../types/session';
import { formatRatePct } from '../utils/format';
import { AugmentBadge, GameAvatar } from './GameIcons';

type HeroRolePill = 'all' | 't1' | 'ad' | 'ap' | 'hybrid_tank';

const HERO_ROLE_PILLS: Array<{ id: HeroRolePill; label: string }> = [
  { id: 'all', label: '全部' },
  { id: 't1', label: 'T1·强势' },
  { id: 'ad', label: 'AD·物理' },
  { id: 'ap', label: 'AP·法系' },
  { id: 'hybrid_tank', label: '双修·坦辅' },
];

const AUG_RARITY_PILLS: Array<{ id: RarityFilter; label: string }> = [
  { id: 'all', label: '全部' },
  { id: 'prismatic', label: '棱彩' },
  { id: 'gold', label: '黄金' },
  { id: 'silver', label: '白银' },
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
  onToggleInteractive?: () => void;
  uiScale?: UiScale;
  onCycleUiScale?: () => void;
  compactOverlay?: boolean;
}

function heartsteelTheme(verdict: HeartsteelAdviceView['verdict']): {
  card: string;
  badge: string;
  dot: string;
} {
  switch (verdict) {
    case 'strong_buy':
      return {
        card: 'border-emerald-400/60 bg-emerald-950/35',
        badge: 'border-emerald-400/65 bg-emerald-500/20 text-emerald-200',
        dot: 'bg-emerald-400',
      };
    case 'situational':
      return {
        card: 'border-amber-400/60 bg-amber-950/30',
        badge: 'border-amber-400/65 bg-amber-500/20 text-[#FDE68A]',
        dot: 'bg-amber-400',
      };
    case 'trap_avoid':
      return {
        card: 'border-rose-500/65 bg-rose-950/35',
        badge: 'border-rose-400/65 bg-rose-500/20 text-rose-200',
        dot: 'bg-rose-400',
      };
    default:
      return {
        card: 'border-slate-500/45 bg-slate-900/60',
        badge: 'border-slate-400/45 bg-slate-700/40 text-slate-200',
        dot: 'bg-slate-400',
      };
  }
}

function scaleLabel(scale: UiScale | undefined): string {
  if (scale === '100') return '标准';
  if (scale === '130') return '特大';
  return '大字';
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
  onToggleInteractive,
  uiScale = '115',
  onCycleUiScale,
  compactOverlay = false,
}: TacticsDrawerProps) {
  const { state, plan, ui } = projection;
  const [heroPickerOpen, setHeroPickerOpen] = useState(false);
  const [heroQuery, setHeroQuery] = useState('');
  const [heroRolePill, setHeroRolePill] = useState<HeroRolePill>('all');
  const [augPickerOpen, setAugPickerOpen] = useState(false);
  const [augQuery, setAugQuery] = useState('');
  const [augRarityPill, setAugRarityPill] = useState<RarityFilter>('all');
  const [showAllTracks, setShowAllTracks] = useState(false);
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
    const ownedSet = new Set(state.ownedAugments.map((a) => a.id));
    return filterAugments(catalog.augments, ownedSet, augQuery, augRarityPill, 300);
  }, [catalog.augments, state.ownedAugments, augQuery, augRarityPill]);

  const altCandidates = useMemo(() => {
    if (
      state.offeredAugments.length > 0 ||
      state.ownedAugments.length === 0 ||
      (state.lastOfferedAugments ?? []).length === 0
    ) {
      return [];
    }
    const ownedSet = new Set(state.ownedAugments.map((a) => a.id));
    return (state.lastOfferedAugments ?? []).filter((a) => !ownedSet.has(a.id));
  }, [state.offeredAugments.length, state.ownedAugments, state.lastOfferedAugments]);

  const stageMax = Math.max(4, state.stage);
  const hsTheme = heartsteelTheme(plan.heartsteelAdvice.verdict);
  const hasOffset = (ui.drawerOffsetX ?? 0) !== 0 || (ui.drawerOffsetY ?? 0) !== 0;
  const bestScoredCard =
    plan.scoredCards.length > 0
      ? plan.scoredCards.reduce((best, c) => (c.score > best.score ? c : best), plan.scoredCards[0]!)
      : null;

  if (collapsed) {
    return (
      <aside
        onClick={onToggleCollapse}
        role="button"
        tabIndex={0}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            onToggleCollapse?.();
          }
        }}
        className="hex-slide-in flex h-[62px] w-full cursor-pointer items-center justify-between gap-1.5 overflow-hidden rounded-xl border border-[#C8AA6E]/60 bg-[#090D16]/[0.97] px-2 text-[#F0E6D2] shadow-2xl transition hover:border-[#FDE68A]"
      >
        <div className="flex min-w-0 flex-1 items-center gap-1.5">
          {onNudgeDrawerOffset && (
            <button
              type="button"
              onMouseDown={handleDragStart}
              onClick={(e) => e.stopPropagation()}
              onDoubleClick={(e) => {
                e.stopPropagation();
                onNudgeDrawerOffset(0, 0, true);
              }}
              className="shrink-0 cursor-grab rounded p-0.5 text-slate-400 hover:bg-white/10 hover:text-[#FDE68A] active:cursor-grabbing"
              title="按住拖动避让 WeGame 弹窗，双击重置位置"
              aria-label="拖动右侧面板位置"
            >
              <GripVertical className="h-4 w-4" />
            </button>
          )}
          <div className="shrink-0">
            <GameAvatar src={plan.heroIconUrl} name={plan.heroName} size="sm" />
          </div>
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-1">
              <span className="truncate text-sm font-bold leading-tight text-[#F0E6D2]">
                {plan.heroName}
              </span>
              <span
                className={`h-2 w-2 shrink-0 rounded-full ${hsTheme.dot}`}
                title={`心之钢评估：${plan.heartsteelAdvice.badge}`}
              />
            </div>
            <div className="truncate text-xs leading-tight text-slate-300">
              {plan.activeTrack ? plan.activeTrack.name : '智能最优'}
            </div>
          </div>
        </div>

        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            onToggleCollapse?.();
          }}
          className="inline-flex shrink-0 items-center gap-0.5 whitespace-nowrap rounded-lg border border-[#C8AA6E]/75 bg-gradient-to-r from-[#C8AA6E]/25 to-[#0AC8B9]/20 px-2.5 py-1.5 text-xs font-extrabold text-[#FDE68A] transition hover:border-[#FDE68A] hover:from-[#C8AA6E]/35 hover:to-[#0AC8B9]/30"
        >
          展开
          <ChevronDown className="h-3.5 w-3.5 shrink-0" />
        </button>
      </aside>
    );
  }

  return (
    <aside
      className={`hex-slide-in relative w-full rounded-xl border border-[#C8AA6E]/45 bg-[#090D16]/[0.97] text-[#F0E6D2] shadow-2xl ${
        compactOverlay ? 'flex max-h-[calc(100vh-8px)] flex-col overflow-hidden' : 'w-[416px] overflow-visible'
      }`}
    >
      <div className="hex-shimmer-bar h-0.5 w-full shrink-0 rounded-t-xl" />

      {/* Header (2-row anti-crowding layout) */}
      <div className="shrink-0 space-y-2 border-b border-white/10 px-3 py-2.5">
        {/* Row 1: Drag Handle + Hero + Pin + Collapse */}
        <div className="flex items-center justify-between gap-2">
          <div className="flex min-w-0 flex-1 items-center gap-2">
            {onNudgeDrawerOffset && (
              <button
                type="button"
                onMouseDown={handleDragStart}
                onDoubleClick={() => onNudgeDrawerOffset(0, 0, true)}
                className="shrink-0 cursor-grab rounded p-1 text-slate-400 hover:bg-white/10 hover:text-[#FDE68A] active:cursor-grabbing"
                title="按住拖动避让 WeGame 弹窗，双击重置位置"
                aria-label="拖动右侧面板位置"
              >
                <GripVertical className="h-4 w-4" />
              </button>
            )}

            <button
              type="button"
              onClick={() => setHeroPickerOpen((v) => !v)}
              className="group relative shrink-0"
              title="点击搜索切换英雄"
            >
              <GameAvatar src={plan.heroIconUrl} name={plan.heroName} size="md" />
            </button>

            <button
              type="button"
              onClick={() => setHeroPickerOpen((v) => !v)}
              className="inline-flex min-w-0 items-center gap-1.5 text-base font-bold text-[#F0E6D2] hover:text-[#0AC8B9]"
            >
              <span className="truncate">{plan.heroName}</span>
              <span className="shrink-0 rounded border border-[#0AC8B9]/40 bg-[#0AC8B9]/15 px-1.5 py-0.5 text-xs font-semibold text-[#8FF6ED]">
                换英雄 ▾
              </span>
            </button>
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            {onTogglePin && (
              <button
                type="button"
                onClick={onTogglePin}
                className={`inline-flex shrink-0 items-center gap-1 rounded-md border px-2 py-1 text-xs font-bold transition ${
                  ui.drawerPinned
                    ? 'border-[#0AC8B9] bg-[#0AC8B9]/25 text-[#8FF6ED]'
                    : 'border-white/15 bg-[#101828] text-slate-300 hover:border-[#0AC8B9]/60 hover:text-white'
                }`}
                title={
                  ui.drawerPinned
                    ? '已钉住：选牌后保持展开（点击切回自动收起）'
                    : '默认选完牌自动收起（点击钉住保持常驻展开）'
                }
              >
                <Pin className="h-3.5 w-3.5 shrink-0" />
                {ui.drawerPinned ? '已钉住' : '钉住'}
              </button>
            )}

            {onToggleCollapse && (
              <button
                type="button"
                onClick={onToggleCollapse}
                className="inline-flex shrink-0 items-center gap-1 rounded-md border border-[#C8AA6E]/80 bg-[#C8AA6E]/25 px-2.5 py-1 text-xs font-extrabold text-[#FDE68A] transition hover:border-[#FDE68A] hover:bg-[#C8AA6E]/35"
                title="收起为右上角紧凑胶囊"
              >
                <ChevronUp className="h-3.5 w-3.5 shrink-0" />
                收起
              </button>
            )}
          </div>
        </div>

        {/* Row 2: Stats + Band + Font Scale + Reset Offset */}
        <div className="flex flex-wrap items-center justify-between gap-1.5">
          <div className="flex items-center gap-1.5 text-xs font-medium tabular-nums text-slate-300">
            <span>{plan.damageProfile}</span>
            <span>·</span>
            <span>胜率 {formatRatePct(plan.heroBaseWinRate)}</span>
            <span>·</span>
            <span className="font-mono font-bold text-[#FDE68A]">{state.board.currentGold}G</span>
          </div>

          <div className="flex flex-wrap items-center gap-1">
            <button
              type="button"
              onClick={() => onSetBand(state.band === 'all' ? 'top' : 'all')}
              className="rounded-md border border-[#C8AA6E]/45 bg-[#101828] px-2 py-0.5 text-xs font-semibold text-[#F0E6D2] hover:border-[#0AC8B9]"
              title="切换全分段 / 前5% 胜率样本"
            >
              {state.band === 'top' ? '前5%' : '全分段'}
            </button>

            {onCycleUiScale && (
              <button
                type="button"
                onClick={onCycleUiScale}
                className="inline-flex items-center gap-1 rounded-md border border-[#0AC8B9]/40 bg-[#101828] px-2 py-0.5 text-xs font-semibold text-[#8FF6ED] hover:border-[#0AC8B9]"
                title="点击切换 UI 字号大小（标准 / 大字 / 特大）"
              >
                <Type className="h-3 w-3" />
                {scaleLabel(uiScale)}
              </button>
            )}

            {hasOffset && onNudgeDrawerOffset && (
              <button
                type="button"
                onClick={() => onNudgeDrawerOffset(0, 0, true)}
                className="inline-flex items-center gap-1 rounded-md border border-amber-400/50 bg-amber-500/15 px-2 py-0.5 text-xs font-semibold text-[#FDE68A] hover:bg-amber-500/25"
                title="恢复右侧面板默认位置"
              >
                <RotateCcw className="h-3 w-3" />
                重置位置
              </button>
            )}

            {!compactOverlay && onToggleInteractive && (
              <button
                type="button"
                onClick={onToggleInteractive}
                className={`rounded-md border p-1 transition ${
                  ui.overlayInteractive
                    ? 'border-emerald-400/60 bg-emerald-500/20 text-emerald-200'
                    : 'border-slate-600/60 bg-[#101828] text-slate-300'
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
          </div>
        </div>
      </div>

      {/* Searchable + Mouse-Only Hero Picker Popover */}
      {heroPickerOpen && (
        <div className="absolute top-16 right-3 left-3 z-30 rounded-xl border border-[#C8AA6E]/55 bg-[#090D16] p-3 shadow-2xl">
          <div className="mb-2 flex items-center gap-2 rounded-lg border border-white/15 bg-[#050810] px-2.5 py-1.5">
            <Search className="h-4 w-4 text-slate-400" />
            <input
              type="text"
              value={heroQuery}
              onChange={(e) => setHeroQuery(e.target.value)}
              placeholder="搜中文名 / 俗称(大嘴/火男) / slug..."
              className="w-full bg-transparent text-sm text-white outline-none placeholder:text-slate-500"
              autoFocus
            />
          </div>
          <div className="mb-2 flex flex-wrap gap-1.5">
            {HERO_ROLE_PILLS.map((pill) => (
              <button
                key={pill.id}
                type="button"
                onClick={() => setHeroRolePill(pill.id)}
                className={`rounded-md border px-2 py-1 text-xs font-semibold transition ${
                  heroRolePill === pill.id
                    ? 'border-[#0AC8B9] bg-[#0AC8B9]/20 text-[#8FF6ED]'
                    : 'border-white/10 bg-white/5 text-slate-300 hover:border-white/25'
                }`}
              >
                {pill.label}
              </button>
            ))}
          </div>
          <div className="grid max-h-60 grid-cols-2 gap-1.5 overflow-y-auto pr-1">
            {filteredHeroes.map((h) => (
              <button
                key={h.id}
                type="button"
                onClick={() => {
                  onSelectHero(h.id);
                  setHeroPickerOpen(false);
                  setHeroQuery('');
                }}
                className={`flex items-center gap-2 rounded-lg border px-2 py-1.5 text-left text-xs transition ${
                  h.id === state.heroId
                    ? 'border-[#0AC8B9] bg-[#0AC8B9]/20 text-white'
                    : 'border-white/5 bg-white/5 text-slate-200 hover:border-white/20'
                }`}
              >
                <GameAvatar src={h.iconUrl} name={h.name} size="xs" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1">
                    <span className="truncate font-bold">{h.name}</span>
                    {(h.tier === 1 || h.tier === 2) && (
                      <span
                        className={`shrink-0 rounded px-1 py-0 text-xs font-bold ${
                          h.tier === 1
                            ? 'bg-amber-500/20 text-amber-300'
                            : 'bg-sky-500/20 text-sky-300'
                        }`}
                      >
                        T{h.tier}
                      </span>
                    )}
                  </div>
                  <div className="truncate text-xs text-slate-400">{h.slug}</div>
                </div>
              </button>
            ))}
          </div>
        </div>
      )}

      <div
        className={`flex flex-col gap-3 p-3 text-sm ${
          compactOverlay ? 'flex-1 overflow-y-auto overscroll-contain pr-1' : ''
        }`}
      >
        {/* Stage & Owned Augments */}
        <section className="rounded-lg border border-white/10 bg-[#0E1524]/85 p-2.5">
          <div className="mb-2 flex items-center justify-between">
            <div className="flex items-center gap-1.5">
              {Array.from({ length: stageMax }, (_, i) => i + 1).map((s) => (
                <span
                  key={s}
                  className={`rounded px-2 py-0.5 font-mono text-xs font-bold tabular-nums ${
                    s === state.stage
                      ? 'bg-[#0AC8B9] text-[#05101C]'
                      : s < state.stage
                        ? 'bg-[#C8AA6E]/30 text-[#F0E6D2]'
                        : 'bg-white/5 text-slate-400'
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
                  className="inline-flex items-center gap-1 rounded-md border border-rose-400/45 bg-rose-500/15 px-2 py-1 text-xs font-semibold text-rose-200 transition hover:border-rose-400 hover:bg-rose-500/30 hover:text-white"
                >
                  清空重录
                </button>
              )}
              <button
                type="button"
                onClick={() => setAugPickerOpen((v) => !v)}
                className="inline-flex items-center gap-1 rounded-md border border-[#0AC8B9]/45 bg-[#0AC8B9]/15 px-2.5 py-1 text-xs font-semibold text-[#8FF6ED] hover:bg-[#0AC8B9]/25"
              >
                <Plus className="h-3.5 w-3.5" />
                补录海克斯
              </button>
            </div>
          </div>

          {state.ownedAugments.length > 0 ? (
            <div className="flex flex-wrap gap-1.5">
              {state.ownedAugments.map((aug) => (
                <AugmentBadge
                  key={aug.id}
                  name={aug.name}
                  rarity={aug.rarity}
                  removable
                  onRemove={() => onRemoveAugment(aug.id)}
                />
              ))}
            </div>
          ) : (
            <div className="text-xs text-slate-300">尚未锁定海克斯，选牌或点击右上角「补录海克斯」</div>
          )}

          {onReplaceLastAugment && altCandidates.length > 0 && (
            <div className="mt-2 flex flex-wrap items-center gap-1.5 rounded-lg border border-amber-400/40 bg-amber-500/10 px-2.5 py-1.5 text-xs">
              <span className="font-semibold text-[#FDE68A]">
                🔄 识别有误？点此一键改选本轮其它卡：
              </span>
              {altCandidates.map((alt) => (
                <button
                  key={alt.id}
                  type="button"
                  onClick={() => onReplaceLastAugment(alt.id)}
                  title={`将最后一张已选海克斯替换为「${alt.name}」`}
                  className="inline-flex items-center gap-1 rounded-md border border-[#0AC8B9]/60 bg-[#0AC8B9]/20 px-2 py-0.5 text-xs font-bold text-[#B6F7F1] transition hover:border-[#8FF6ED] hover:bg-[#0AC8B9]/35 hover:text-white"
                >
                  ⇄ {alt.name}
                </button>
              ))}
            </div>
          )}

          {augPickerOpen && (
            <div className="mt-2 rounded-lg border border-[#0AC8B9]/40 bg-[#060A12] p-2.5">
              <input
                type="text"
                value={augQuery}
                onChange={(e) => setAugQuery(e.target.value)}
                placeholder="搜索海克斯名称补录..."
                className="mb-2 w-full rounded-md border border-white/15 bg-[#0E1524] px-2.5 py-1.5 text-xs text-white outline-none"
              />
              <div className="mb-2 flex flex-wrap gap-1">
                {AUG_RARITY_PILLS.map((pill) => (
                  <button
                    key={pill.id}
                    type="button"
                    onClick={() => setAugRarityPill(pill.id)}
                    className={`rounded border px-2 py-0.5 text-xs font-semibold transition ${
                      augRarityPill === pill.id
                        ? 'border-[#0AC8B9] bg-[#0AC8B9]/20 text-[#8FF6ED]'
                        : 'border-white/10 bg-white/5 text-slate-300 hover:border-white/25'
                    }`}
                  >
                    {pill.label}
                  </button>
                ))}
              </div>
              <div className="flex max-h-52 flex-wrap gap-1.5 overflow-y-auto pr-0.5">
                {filteredAugments.map((a) => (
                  <button
                    key={a.id}
                    type="button"
                    onClick={() => {
                      onLockAugment(a.id);
                      setAugPickerOpen(false);
                      setAugQuery('');
                    }}
                    className="rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-xs font-medium text-slate-100 hover:border-[#0AC8B9] hover:text-white"
                  >
                    + {a.name}
                  </button>
                ))}
              </div>
            </div>
          )}
        </section>

        {/* Section A — 流派一键切换 (Live Dynamic Auto + Visual Track Cards) */}
        <section>
          <div className="mb-2 flex items-center justify-between">
            <span className="inline-flex items-center gap-1.5 text-base font-bold text-[#F0E6D2]">
              <Sparkles className="h-4 w-4 text-[#C8AA6E]" />
              流派一键切换
            </span>
          </div>

          <div className="flex flex-col gap-2">
            {/* Live Dynamic Smart-Optimal Card */}
            <button
              type="button"
              onClick={() => onSelectTrack(null)}
              className={`flex flex-col gap-1 rounded-xl border p-2.5 text-left transition ${
                state.selectedTrackId === null
                  ? 'border-[#0AC8B9] bg-[#0AC8B9]/15 shadow-md'
                  : 'border-white/10 bg-[#0E1524]/85 hover:border-[#0AC8B9]/55'
              }`}
            >
              <div className="flex items-center justify-between gap-2">
                <span className="text-sm font-bold text-[#8FF6ED]">🤖 智能最优（实时动态）</span>
                {state.selectedTrackId === null && plan.activeTrack && (
                  <span className="shrink-0 rounded bg-[#0AC8B9]/25 px-1.5 py-0.5 font-mono text-xs font-bold tabular-nums text-[#8FF6ED]">
                    {Math.round(plan.activeTrack.affinityScore)}%
                  </span>
                )}
              </div>
              <p className="truncate text-xs font-semibold text-[#F0E6D2]">
                {state.selectedTrackId !== null
                  ? '当前已手动锁定流派 · 点此切回智能最优动态跟随'
                  : plan.activeTrack
                    ? `实时指向：${plan.activeTrack.name} · ${Math.round(plan.activeTrack.affinityScore)}%`
                    : '实时评估当前英雄最优流派'}
              </p>
              {state.selectedTrackId === null && plan.activeTrack?.liveReason && (
                <p className="truncate text-xs text-slate-300">{plan.activeTrack.liveReason}</p>
              )}
            </button>

            {(showAllTracks
              ? plan.recommendedTracks
              : plan.recommendedTracks.slice(0, 3)
            ).map((t) => {
              const isManuallyLocked = state.selectedTrackId === t.id;
              const active =
                isManuallyLocked ||
                (state.selectedTrackId === null && plan.activeTrack?.id === t.id);
              return (
                <button
                  key={t.id}
                  type="button"
                  onClick={() => onSelectTrack(t.id)}
                  className={`flex items-center justify-between gap-2 rounded-xl border p-2.5 text-left transition ${
                    isManuallyLocked
                      ? 'border-[#C8AA6E] bg-[#C8AA6E]/20 shadow-md'
                      : active
                        ? 'border-[#C8AA6E]/60 bg-[#C8AA6E]/10'
                        : 'border-white/10 bg-[#0E1524]/85 hover:border-[#0AC8B9]/55'
                  }`}
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="truncate text-sm font-bold text-[#F0E6D2]">{t.name}</span>
                      <span className="shrink-0 rounded bg-[#0AC8B9]/20 px-1.5 py-0.5 font-mono text-xs font-bold tabular-nums text-[#8FF6ED]">
                        适配 {Math.round(t.affinityScore)}%
                      </span>
                    </div>
                    {isManuallyLocked && (
                      <p className="mt-0.5 truncate text-xs font-bold text-[#FDE68A]">
                        📌 已手动锁定此流派（海克斯与出装已按此流派重排）
                      </p>
                    )}
                    <p className="mt-0.5 truncate text-xs text-slate-300">
                      {t.liveReason || t.skillPriorityNote}
                    </p>
                  </div>

                  {t.coreItemPreviews.length > 0 && (
                    <div className="flex shrink-0 items-center gap-1">
                      {t.coreItemPreviews.slice(0, 3).map((item) => (
                        <GameAvatar key={item.id} src={item.iconUrl} name={item.name} size="xs" />
                      ))}
                    </div>
                  )}
                </button>
              );
            })}

            {plan.recommendedTracks.length > 3 && (
              <button
                type="button"
                onClick={() => setShowAllTracks((v) => !v)}
                className="rounded-lg border border-white/10 bg-[#0E1524]/70 py-1 text-center text-xs font-semibold text-slate-300 transition hover:border-[#0AC8B9]/55 hover:text-[#8FF6ED]"
              >
                {showAllTracks
                  ? '收起更多流派 ▴'
                  : `展开更多流派 ▾ (+${plan.recommendedTracks.length - 3})`}
              </button>
            )}
          </div>

          {bestScoredCard && (
            <div className="mt-2 rounded-lg border border-[#0AC8B9]/40 bg-[#0AC8B9]/10 px-2.5 py-1.5 text-xs font-semibold text-[#B6F7F1]">
              ⚡ 当前 {plan.scoredCards.length} 张候选海克斯评分已按「
              {plan.activeTrack ? plan.activeTrack.name : '智能最优'}」实时重算（首推：
              {bestScoredCard.name} {bestScoredCard.score}分）
            </div>
          )}
        </section>

        {/* Section B — 心之钢 / 钢化你心 · 叠层顾问 */}
        <section className={`rounded-xl border p-3 ${hsTheme.card}`}>
          <div className="mb-1.5 flex items-center justify-between gap-2">
            <span className="inline-flex items-center gap-1.5 text-sm font-bold text-[#F0E6D2]">
              <Heart className="h-4 w-4 text-rose-400" />
              心之钢 / 钢化你心 · 叠层顾问
            </span>
            <span className={`rounded-md border px-2 py-0.5 text-xs font-bold ${hsTheme.badge}`}>
              {plan.heartsteelAdvice.badge}
            </span>
          </div>

          <p className="mb-2 text-sm leading-snug text-[#F1F5F9]">{plan.heartsteelAdvice.reason}</p>

          {plan.heartsteelAdvice.verdict === 'trap_avoid' && plan.heartsteelAdvice.recommendedAltItem && (
            <div className="mb-2.5 flex items-center gap-2 rounded-lg border border-rose-400/45 bg-rose-500/15 px-2.5 py-1.5 text-xs font-bold text-rose-100">
              <span>推荐改出：</span>
              <GameAvatar
                src={plan.heartsteelAdvice.recommendedAltItem.iconUrl}
                name={plan.heartsteelAdvice.recommendedAltItem.name}
                size="xs"
              />
              <span>{plan.heartsteelAdvice.recommendedAltItem.name}</span>
            </div>
          )}

          <div className="mb-1.5 flex items-center justify-between text-xs text-slate-300">
            <span className="font-semibold text-[#F0E6D2]">
              敌方近战{' '}
              <span className="font-mono font-bold text-[#8FF6ED]">
                {plan.heartsteelAdvice.enemyMeleeCount !== null
                  ? `${plan.heartsteelAdvice.enemyMeleeCount}/5`
                  : '未识别'}
              </span>
              {state.board.enemyMeleeOverride !== null && (
                <span className="ml-1 text-[11px] text-[#FDE68A]">(手动)</span>
              )}
            </span>
            <span className="text-[11px] text-slate-400">0-1 慎出 · 3+ 爽叠</span>
          </div>

          <div className="grid grid-cols-7 gap-1">
            {([0, 1, 2, 3, 4, 5] as const).map((cnt) => {
              const active = plan.heartsteelAdvice.enemyMeleeCount === cnt;
              const tierStyle =
                cnt <= 1
                  ? active
                    ? 'border-rose-400 bg-rose-500/30 text-white'
                    : 'border-white/15 bg-[#090D16]/80 text-slate-200 hover:border-rose-400/60'
                  : cnt === 2
                    ? active
                      ? 'border-amber-400 bg-amber-500/30 text-white'
                      : 'border-white/15 bg-[#090D16]/80 text-slate-200 hover:border-amber-400/60'
                    : active
                      ? 'border-emerald-400 bg-emerald-500/30 text-white'
                      : 'border-white/15 bg-[#090D16]/80 text-slate-200 hover:border-emerald-400/60';
              const tierHint = cnt <= 1 ? '0-1 慎出' : cnt === 2 ? '2 均衡' : '3+ 爽叠';
              return (
                <button
                  key={cnt}
                  type="button"
                  onClick={() => onSetEnemyMeleeCount?.(cnt)}
                  title={`敌方 ${cnt} 名近战（${tierHint}）`}
                  className={`rounded-md border py-1.5 font-mono text-xs font-bold tabular-nums transition ${tierStyle}`}
                >
                  {cnt}
                </button>
              );
            })}
            <button
              type="button"
              onClick={() => onSetEnemyMeleeCount?.(null)}
              title="自动跟随 2999 敌方近战识别"
              className={`rounded-md border py-1.5 text-xs font-bold transition ${
                state.board.enemyMeleeOverride === null
                  ? 'border-[#0AC8B9] bg-[#0AC8B9]/25 text-[#8FF6ED]'
                  : 'border-white/15 bg-[#090D16]/80 text-slate-200 hover:border-[#0AC8B9]/60'
              }`}
            >
              自动
            </button>
          </div>
        </section>

        {/* Section C — 出装路线（点击装备标记已出 ✓） */}
        <section className="rounded-xl border border-white/10 bg-[#0E1524]/85 p-3">
          <div className="mb-1 flex items-center justify-between gap-2">
            <div className="flex items-center gap-1.5">
              <span className="inline-flex items-center gap-1.5 text-base font-bold text-[#F0E6D2]">
                <Swords className="h-4 w-4 text-[#C8AA6E]" />
                出装路线
              </span>
              <span className="rounded bg-[#0AC8B9]/15 px-1.5 py-0.5 text-[11px] font-semibold text-[#8FF6ED]">
                点装备标记已出
              </span>
            </div>
            <span className="rounded bg-white/10 px-2 py-0.5 font-mono text-xs font-bold text-[#8FF6ED]">
              加点 {plan.skillOrder}
            </span>
          </div>
          <p className="mb-2.5 text-xs text-slate-300">
            已出 {state.board.ownedItems.length}/6 件 · 点击装备图标切换已购状态
          </p>

          <div className="grid grid-cols-3 gap-2">
            {plan.coreItems.map((item) => {
              const owned = ownedItemIds.has(item.id);
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onToggleOwnedItem?.(item.id)}
                  className={`relative flex flex-col items-center gap-1.5 rounded-lg border p-2 text-center transition ${
                    owned
                      ? 'border-emerald-400/75 bg-emerald-500/20'
                      : 'border-white/10 bg-[#070B14] hover:border-[#C8AA6E]/60'
                  }`}
                >
                  {owned && (
                    <span className="absolute top-1 right-1 inline-flex items-center gap-0.5 rounded bg-emerald-500 px-1 py-0.5 text-xs font-bold text-[#05101C]">
                      <Check className="h-3 w-3" />
                      已出
                    </span>
                  )}
                  <img
                    src={item.iconUrl}
                    alt={item.name}
                    className="h-9 w-9 rounded-md border border-[#C8AA6E]/40 object-cover"
                  />
                  <span className="line-clamp-1 text-sm font-semibold text-[#F1F5F9]">{item.name}</span>
                  <span className="font-mono text-xs font-bold tabular-nums text-[#FDE68A]">
                    {item.gold}G
                  </span>
                </button>
              );
            })}
          </div>

          {plan.flexItems.length > 0 && (
            <div className="mt-2.5 flex flex-wrap items-center gap-1.5 border-t border-white/10 pt-2.5">
              <span className="shrink-0 text-xs font-semibold text-slate-300">备选：</span>
              {plan.flexItems.map((item) => {
                const owned = ownedItemIds.has(item.id);
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => onToggleOwnedItem?.(item.id)}
                    className={`inline-flex items-center gap-1.5 rounded-md border px-2 py-1 text-xs font-semibold transition ${
                      owned
                        ? 'border-emerald-400/75 bg-emerald-500/20 text-emerald-100'
                        : 'border-white/15 bg-white/5 text-slate-100 hover:border-[#0AC8B9]/60'
                    }`}
                  >
                    <GameAvatar src={item.iconUrl} name={item.name} size="xs" />
                    <span>{item.name}</span>
                    {owned && <span className="text-emerald-300">✓</span>}
                  </button>
                );
              })}
            </div>
          )}

          <p className="mt-2 text-xs leading-snug text-slate-300">{plan.skillPriorityNote}</p>
        </section>

        {/* Counter Alerts */}
        {plan.counterAlerts.length > 0 && (
          <section className="flex flex-col gap-2">
            {plan.counterAlerts.map((alert) => (
              <div
                key={alert.id}
                className="rounded-xl border border-rose-500/55 bg-rose-950/35 p-3"
              >
                <div className="mb-1 flex items-center gap-1.5 text-sm font-bold text-rose-200">
                  <AlertTriangle className="h-4 w-4 text-rose-400" />
                  {alert.badge}
                </div>
                <p className="mb-2 text-sm leading-snug text-rose-100/95">{alert.reason}</p>
                <div className="flex flex-wrap gap-1.5">
                  {alert.recommendedItems.map((item) => {
                    const owned = ownedItemIds.has(item.id);
                    return (
                      <button
                        key={item.id}
                        type="button"
                        onClick={() => onToggleOwnedItem?.(item.id)}
                        className={`inline-flex items-center gap-1.5 rounded-md border px-2 py-1 text-xs font-semibold transition ${
                          owned
                            ? 'border-emerald-400/75 bg-emerald-500/25 text-emerald-100'
                            : 'border-rose-400/45 bg-rose-500/20 text-rose-100 hover:border-rose-300'
                        }`}
                      >
                        <GameAvatar src={item.iconUrl} name={item.name} size="xs" />
                        <span>{item.name}</span>
                        {owned && <span className="text-emerald-300">✓</span>}
                      </button>
                    );
                  })}
                </div>
              </div>
            ))}
          </section>
        )}

        {/* Fountain Shopping Assistant */}
        <section
          className={`rounded-xl border p-3 ${
            state.board.isDead
              ? 'hex-pulse-amber border-amber-400/75 bg-amber-950/35'
              : 'border-white/10 bg-[#0E1524]/85'
          }`}
        >
          <div className="mb-2 flex items-center justify-between">
            <span className="inline-flex items-center gap-1.5 text-sm font-bold text-[#FDE68A]">
              <ShoppingBag className="h-4 w-4" />
              {state.board.isDead
                ? (state.board.respawnTimer ?? 0) > 0
                  ? `阵亡补装窗 · ${(state.board.respawnTimer ?? 0).toFixed(0)}s 后复活`
                  : '灰屏泉水购物助手'
                : '泉水补装计算器'}
            </span>
            <span className="inline-flex items-center gap-1 font-mono text-sm font-bold tabular-nums text-[#FDE68A]">
              <Coins className="h-3.5 w-3.5" />
              {state.board.currentGold}G
            </span>
          </div>

          {plan.shoppingPlan.immediateBuys.length > 0 && (
            <div className="mb-2 flex flex-wrap gap-1.5">
              {plan.shoppingPlan.immediateBuys.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onToggleOwnedItem?.(item.id)}
                  className="inline-flex items-center gap-1.5 rounded-md border border-amber-400/50 bg-amber-500/20 px-2.5 py-1 text-xs font-bold text-amber-100 hover:bg-amber-500/30"
                >
                  <GameAvatar src={item.iconUrl} name={item.name} size="xs" />
                  <span>{item.name}</span>
                  <span className="font-mono text-xs tabular-nums text-[#FDE68A]">{item.gold}G</span>
                </button>
              ))}
            </div>
          )}

          <div className="flex flex-wrap gap-2 text-xs font-medium tabular-nums text-slate-200">
            {plan.shoppingPlan.deductedGold > 0 && (
              <span className="rounded bg-emerald-500/20 px-2 py-0.5 text-emerald-200">
                散件抵扣 -{plan.shoppingPlan.deductedGold}G
              </span>
            )}
            {!plan.shoppingPlan.canCompleteNow && plan.shoppingPlan.remainingGoldToFinish > 0 && (
              <span className="rounded bg-white/10 px-2 py-0.5 text-slate-100">
                距成装还差 {plan.shoppingPlan.remainingGoldToFinish}G
              </span>
            )}
          </div>

          <p className="mt-2 text-sm leading-snug text-[#F1F5F9]">{plan.shoppingPlan.rationale}</p>
        </section>

        {ui.coachTip && (
          <div className="rounded-lg border border-[#0AC8B9]/35 bg-[#0AC8B9]/10 px-3 py-2 text-xs text-[#B6F7F1]">
            {ui.coachTip}
          </div>
        )}
      </div>

      {/* Sticky Footer Bar for quick collapse & pin status */}
      {onToggleCollapse && (
        <div className="flex shrink-0 items-center justify-between gap-2 border-t border-white/10 bg-[#070B14]/95 px-3 py-2">
          <span className="truncate text-xs text-slate-300">
            {ui.drawerPinned
              ? '📌 已钉住（选牌后保持展开）'
              : '🤖 选牌后自动收起中（点📌可常驻）'}
          </span>
          <button
            type="button"
            onClick={onToggleCollapse}
            className="inline-flex shrink-0 items-center gap-1 rounded-md border border-[#C8AA6E]/75 bg-[#C8AA6E]/20 px-2.5 py-1 text-xs font-extrabold text-[#FDE68A] transition hover:border-[#FDE68A] hover:bg-[#C8AA6E]/35"
          >
            <ChevronUp className="h-3.5 w-3.5 shrink-0" />
            收起右侧面板
          </button>
        </div>
      )}
    </aside>
  );
}
