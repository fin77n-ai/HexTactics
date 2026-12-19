import {
  Check,
  Dices,
  Gem,
  Lock,
  MousePointerClick,
  RefreshCw,
  ScanSearch,
  Sparkles,
  X,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import type { AugmentRarity, CardTag, ScoredCardView, TacticalPlanView } from '../types/session';
import { formatRatePct, formatSignedRatePct } from '../utils/format';
import { rarityTopBorder } from './GameIcons';

interface CardsHudProps {
  plan: TacticalPlanView;
  overlayInteractive: boolean;
  onLockCard: (augmentId: string) => void;
  onToggleInteractive?: () => void;
  onRescan?: () => void;
  onDismissOffer?: () => void;
  onSimulateDeal?: () => void;
  compactOverlay?: boolean;
}

function tagStyle(tag: CardTag): string {
  switch (tag) {
    case 'best_pivot':
      return 'border-emerald-400/50 bg-emerald-500/15 text-emerald-200';
    case 'pivot':
    case 'synergy':
      return 'border-[#0ED3C5]/50 bg-[#0ED3C5]/15 text-[#9DF7F0]';
    case 'stat_high':
      return 'border-amber-400/50 bg-amber-500/15 text-amber-200';
    case 'quest':
      return 'border-fuchsia-400/50 bg-fuchsia-500/15 text-fuchsia-200';
    case 'trap':
      return 'border-rose-500/60 bg-rose-500/15 text-rose-200';
    default:
      return 'border-white/10 bg-white/[0.06] text-slate-200';
  }
}

function rarityIconRing(rarity: AugmentRarity): string {
  if (rarity === 'prismatic') return 'border-cyan-300/70 bg-gradient-to-br from-cyan-500/25 via-fuchsia-500/25 to-amber-400/25 text-cyan-200';
  if (rarity === 'gold') return 'border-amber-400/70 bg-amber-500/20 text-amber-200';
  return 'border-slate-400/50 bg-slate-500/20 text-slate-200';
}

function rankPillLabel(
  card: ScoredCardView,
  isBest: boolean,
  rankOrder: number,
): { text: string; cls: string } {
  if (card.tag === 'trap') {
    return {
      text: '慎选陷阱',
      cls: 'border-rose-400/75 bg-rose-500/25 text-rose-100',
    };
  }
  if (isBest) {
    return {
      text: '#1 必拿',
      cls: 'border-amber-300/85 bg-amber-400/25 text-amber-200',
    };
  }
  if (card.tag === 'synergy' || card.tag === 'pivot' || card.tag === 'best_pivot') {
    return {
      text: `#${rankOrder} 联动`,
      cls: 'border-[#0ED3C5]/65 bg-[#0ED3C5]/20 text-cyan-100',
    };
  }
  return {
    text: `#${rankOrder}`,
    cls: tagStyle(card.tag),
  };
}

function AugmentIcon({
  src,
  name,
  rarity,
  size = 'sm',
}: {
  src?: string;
  name: string;
  rarity: AugmentRarity;
  size?: 'sm' | 'md';
}) {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
  }, [src]);

  const dim = size === 'sm' ? 'h-8 w-8' : 'h-9 w-9';

  if (!src || failed) {
    return (
      <div
        className={`flex shrink-0 items-center justify-center rounded-lg border ${rarityIconRing(rarity)} ${dim}`}
        aria-hidden="true"
      >
        <Gem className="h-4 w-4" />
      </div>
    );
  }

  return (
    <img
      src={src}
      alt={name}
      loading="lazy"
      onError={() => setFailed(true)}
      className={`shrink-0 rounded-lg border object-cover ${rarityIconRing(rarity)} ${dim}`}
    />
  );
}

export function CardsHud({
  plan,
  overlayInteractive,
  onLockCard,
  onToggleInteractive,
  onRescan,
  onDismissOffer,
  onSimulateDeal,
  compactOverlay = false,
}: CardsHudProps) {
  const cards = plan.scoredCards;
  if (cards.length === 0) {
    if (compactOverlay) return null;
    return (
      <div className="hx-card flex min-h-[168px] w-full flex-col items-center justify-center gap-3 px-5 py-6 text-center">
        <div className="flex h-10 w-10 items-center justify-center rounded-xl border border-[#0ED3C5]/35 bg-[#0ED3C5]/10 text-[#0ED3C5]">
          <ScanSearch className="h-5 w-5" />
        </div>
        <div className="space-y-1">
          <p className="text-sm font-bold text-[#F3EFE6]">等待海克斯发牌识别…</p>
          <p className="text-xs text-slate-400">
            实时对局中检测到选牌界面后将自动弹出评分，或点击下方按钮立即演练
          </p>
        </div>
        {onSimulateDeal && (
          <button
            type="button"
            onClick={onSimulateDeal}
            className="inline-flex items-center gap-1.5 rounded-full border border-[#0ED3C5]/45 bg-[#0ED3C5]/15 px-4 py-1.5 text-xs font-bold text-[#9DF7F0] transition hover:bg-[#0ED3C5]/25"
          >
            <Sparkles className="h-3.5 w-3.5" />
            模拟发牌
          </button>
        )}
      </div>
    );
  }

  const bestScore = Math.max(...cards.map((c) => c.score));
  const sortedByScore = [...cards].sort((a, b) => b.score - a.score);
  const rankOrderByAugment = new Map<string, number>();
  sortedByScore.forEach((c, idx) => {
    rankOrderByAugment.set(c.augmentId, idx + 1);
  });

  // Fixed physical slot geometry (3 or 4 columns) so partial 2-of-3 recognition never collapses to grid-cols-2
  const totalSlots = cards.some((c) => c.slotIndex >= 3) || cards.length === 4 ? 4 : 3;
  const slotIndices = Array.from({ length: totalSlots }, (_, idx) => idx);
  const uniqueSlotIndices = new Set(
    cards
      .map((c) => c.slotIndex)
      .filter((idx) => Number.isInteger(idx) && idx >= 0 && idx < totalSlots),
  );
  const hasValidDistinctSlots = uniqueSlotIndices.size === cards.length;
  const slotCards: Array<ScoredCardView | null> = slotIndices.map((slotIdx) => {
    if (hasValidDistinctSlots) {
      return cards.find((c) => c.slotIndex === slotIdx) ?? null;
    }
    return cards[slotIdx] ?? null;
  });

  // High-Contrast Card-Top Floating Pill Bar (compactOverlay mode)
  if (compactOverlay) {
    const pillCols = totalSlots === 4 ? 'grid-cols-4' : 'grid-cols-3';

    return (
      <div data-testid="cards-hud-compact" className="w-full select-none px-1 py-0.5">
        {/* Floating micro-controls */}
        <div className="mb-1.5 flex items-center justify-between gap-1.5 px-0.5">
          <div className="flex min-w-0 items-center gap-1.5">
            <span className="hx-frosted-shell hx-frosted-pill inline-flex items-center gap-1.5 px-2.5 py-0.5 text-xs font-extrabold text-white hud-text-shadow">
              <Sparkles className="h-3.5 w-3.5 text-[#0ED3C5]" />
              <span className="truncate">{plan.heroName}</span>
            </span>
            {plan.shouldReroll && (
              <span className="hex-pulse-amber inline-flex items-center gap-1 rounded-full border border-amber-300/75 bg-amber-500/25 px-2.5 py-0.5 text-xs font-extrabold text-amber-100 backdrop-blur-md">
                <Dices className="h-3.5 w-3.5 text-amber-300" />
                建议换牌
              </span>
            )}
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            {onRescan && (
              <button
                type="button"
                onClick={onRescan}
                className="hx-frosted-shell hx-frosted-pill inline-flex items-center gap-1 px-2.5 py-0.5 text-xs font-bold text-cyan-200 transition hover:border-[#0ED3C5]/65 hover:bg-[#0ED3C5]/20"
                title="重新扫描当前海克斯候选牌"
              >
                <RefreshCw className="h-3 w-3" />
                换牌重扫
              </button>
            )}
            {onDismissOffer && (
              <button
                type="button"
                onClick={onDismissOffer}
                className="hx-frosted-shell hx-frosted-pill inline-flex items-center gap-0.5 px-2.5 py-0.5 text-xs font-bold text-slate-200 transition hover:border-rose-400/60 hover:bg-rose-500/20 hover:text-rose-100"
                title="收起当前候选牌评分条"
              >
                <X className="h-3 w-3" />
                收起
              </button>
            )}
          </div>
        </div>

        {/* Fixed 3- or 4-Slot Physical Alignment Pill Row */}
        <div data-testid="cards-hud-compact-grid" className={`grid gap-2 ${pillCols}`}>
          {slotCards.map((card, slotIdx) => {
            if (!card) {
              return (
                <div
                  key={`slot-placeholder-${slotIdx}`}
                  data-testid={`cards-hud-slot-placeholder-${slotIdx}`}
                  className="hx-frosted-shell hx-pill-card flex items-center justify-center rounded-xl border border-dashed border-white/25 px-3 py-2 text-center"
                >
                  <span className="hud-text-shadow text-xs font-bold text-slate-200">
                    扫描中 · 移开鼠标补齐
                  </span>
                </div>
              );
            }

            const isBest = card.score === bestScore && card.tag !== 'trap';
            const rankOrder = rankOrderByAugment.get(card.augmentId) ?? slotIdx + 1;
            const rank = rankPillLabel(card, isBest, rankOrder);
            return (
              <button
                key={`${slotIdx}-${card.augmentId}`}
                data-testid={`cards-hud-slot-${slotIdx}`}
                type="button"
                onClick={() => onLockCard(card.augmentId)}
                className={`hex-pop-down hx-frosted-shell hx-pill-card group relative flex flex-col justify-between overflow-hidden rounded-xl border text-left transition duration-150 hover:-translate-y-0.5 ${
                  isBest
                    ? 'hex-best-glow border-amber-300/85 ring-1 ring-amber-300/50'
                    : card.tag === 'trap'
                      ? 'border-rose-500/75'
                      : 'border-white/22 hover:border-[#0ED3C5]/70'
                }`}
              >
                {/* Top Arcane hairline */}
                <div
                  className={`h-[2.5px] w-full shrink-0 ${
                    isBest
                      ? 'bg-gradient-to-r from-amber-300 via-[#0ED3C5] to-emerald-400'
                      : card.tag === 'trap'
                        ? 'bg-gradient-to-r from-rose-600 via-rose-400 to-rose-600'
                        : rarityTopBorder(card.rarity)
                  }`}
                />

                <div className="flex min-w-0 flex-1 items-center gap-2.5 px-2.5 py-1.5">
                  {/* Left: Official Augment Icon */}
                  <AugmentIcon
                    src={card.iconUrl}
                    name={card.name}
                    rarity={card.rarity}
                    size="md"
                  />

                  {/* Right: Top title + stats row, Bottom concise reason */}
                  <div className="flex min-w-0 flex-1 flex-col justify-center gap-1">
                    <div className="flex min-w-0 items-center justify-between gap-1.5">
                      <div className="flex min-w-0 items-center gap-1.5">
                        <span
                          className={`shrink-0 rounded-md border px-1.5 py-0.5 text-xs font-extrabold leading-none ${rank.cls}`}
                        >
                          {rank.text}
                        </span>
                        <span className="hud-text-shadow truncate text-[15px] leading-tight font-extrabold text-white drop-shadow">
                          {card.name}
                        </span>
                        {card.opggEndorsed && (
                          <span className="shrink-0 rounded border border-amber-400/60 bg-amber-500/20 px-1.5 py-0.5 font-mono text-xs font-extrabold leading-none text-amber-200">
                            OP
                          </span>
                        )}
                      </div>

                      <div className="flex shrink-0 items-center gap-1.5 font-mono text-xs font-extrabold tabular-nums">
                        {card.opggTier !== null && (
                          <span className="text-amber-200">T{card.opggTier} ·</span>
                        )}
                        <span className="text-cyan-200">胜率 {formatRatePct(card.winRate)}</span>
                        <span
                          className={
                            card.deltaWinRate >= 0 ? 'text-emerald-300' : 'text-rose-300'
                          }
                        >
                          {formatSignedRatePct(card.deltaWinRate)}
                        </span>
                      </div>
                    </div>

                    <div className="hud-text-shadow truncate whitespace-nowrap text-[13px] leading-snug font-bold text-slate-100">
                      {card.rationale}
                    </div>
                  </div>
                </div>
              </button>
            );
          })}
        </div>
      </div>
    );
  }

  // Full Console / Workbench / Inspector View
  const gridCols =
    totalSlots === 4 ? 'grid-cols-2 xl:grid-cols-4' : 'grid-cols-1 sm:grid-cols-3';

  return (
    <div className="w-full select-none">
      {/* Floating Top Pill Bar */}
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2 px-0.5">
        <div className="flex flex-wrap items-center gap-2 text-xs text-slate-100">
          <span className="hx-glass-shell inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-extrabold text-white">
            <Sparkles className="h-3.5 w-3.5 text-[#0ED3C5]" />
            <span>{plan.heroName}</span>
            <span className="text-white/30">/</span>
            <span className="text-cyan-200">
              {plan.activeTrack ? plan.activeTrack.name : '智能最优'}
            </span>
          </span>

          {plan.shouldReroll && (
            <span className="hex-pulse-amber inline-flex items-center gap-1.5 rounded-full border border-amber-300/75 bg-amber-500/20 px-3 py-1 text-xs font-extrabold text-amber-100 backdrop-blur-md">
              <Dices className="h-3.5 w-3.5 text-amber-300" />
              建议换牌：{plan.rerollReason}
            </span>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {onRescan && (
            <button
              type="button"
              onClick={onRescan}
              className="hx-glass-shell inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-bold text-cyan-200 transition hover:border-[#0ED3C5]/65 hover:bg-[#0ED3C5]/20"
              title="重新扫描当前海克斯候选牌"
            >
              <RefreshCw className="h-3.5 w-3.5" />
              换牌重扫
            </button>
          )}

          {onToggleInteractive && (
            <button
              type="button"
              onClick={onToggleInteractive}
              className={`inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs font-bold transition ${
                overlayInteractive
                  ? 'border-emerald-400/60 bg-emerald-500/20 text-emerald-100 hover:bg-emerald-500/30'
                  : 'border-white/20 bg-white/[0.08] text-slate-200 hover:border-white/30'
              }`}
              title="切换悬浮窗可点击 / 鼠标穿透状态"
            >
              {overlayInteractive ? (
                <>
                  <MousePointerClick className="h-3.5 w-3.5" />
                  可点击
                </>
              ) : (
                <>
                  <Lock className="h-3.5 w-3.5" />
                  已穿透
                </>
              )}
            </button>
          )}

          {onDismissOffer && (
            <button
              type="button"
              onClick={onDismissOffer}
              className="hx-glass-shell inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-xs font-bold text-slate-200 transition hover:border-rose-400/60 hover:bg-rose-500/20 hover:text-rose-100"
              title="收起当前候选牌评分条"
            >
              <X className="h-3.5 w-3.5" />
              收起
            </button>
          )}
        </div>
      </div>

      {/* Cards Grid */}
      <div data-testid="cards-hud-full-grid" className={`grid gap-3 ${gridCols}`}>
        {slotCards.map((card, slotIdx) => {
          if (!card) {
            return (
              <div
                key={`slot-placeholder-full-${slotIdx}`}
                data-testid={`cards-hud-slot-placeholder-${slotIdx}`}
                className="hx-glass-shell flex min-h-[160px] items-center justify-center rounded-2xl border border-dashed border-white/25 p-4 text-center"
              >
                <span className="hud-text-shadow text-xs font-bold text-slate-200">
                  扫描中 · 移开鼠标补齐
                </span>
              </div>
            );
          }

          const isBest = card.score === bestScore && card.tag !== 'trap';
          const rankOrder = rankOrderByAugment.get(card.augmentId) ?? slotIdx + 1;
          const rank = rankPillLabel(card, isBest, rankOrder);
          return (
            <button
              key={`${slotIdx}-${card.augmentId}`}
              data-testid={`cards-hud-slot-${slotIdx}`}
              type="button"
              onClick={() => onLockCard(card.augmentId)}
              className={`hex-pop-down hx-glass-shell group relative flex flex-col overflow-hidden rounded-2xl text-left transition duration-150 hover:-translate-y-0.5 ${
                isBest
                  ? 'hex-best-glow border-amber-300/85 ring-1 ring-amber-300/50'
                  : card.tag === 'trap'
                    ? 'border-rose-500/75'
                    : 'border-white/20 hover:border-[#0ED3C5]/65'
              }`}
            >
              {/* Luminous Top Hairline */}
              <div
                className={`h-1 w-full ${
                  isBest
                    ? 'bg-gradient-to-r from-amber-300 via-[#0ED3C5] to-emerald-300'
                    : rarityTopBorder(card.rarity)
                }`}
              />

              <div className="flex flex-1 flex-col gap-2.5 p-3.5">
                {/* Card Title, Icon & Score */}
                <div className="flex items-start justify-between gap-2">
                  <div className="flex min-w-0 flex-1 items-center gap-2.5">
                    <AugmentIcon
                      src={card.iconUrl}
                      name={card.name}
                      rarity={card.rarity}
                      size="md"
                    />
                    <div className="min-w-0 flex-1">
                      <span
                        className={`mb-1 inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-xs font-extrabold tracking-wide ${rank.cls}`}
                      >
                        {isBest && <Sparkles className="h-3 w-3" />}
                        {rank.text}
                      </span>
                      <div className="hud-text-shadow truncate text-[15px] leading-tight font-extrabold text-white drop-shadow">
                        {card.name}
                      </div>
                    </div>
                  </div>
                  <span
                    className={`shrink-0 rounded-xl px-2.5 py-0.5 font-mono text-sm font-extrabold tabular-nums ${
                      card.tag === 'trap'
                        ? 'bg-rose-500/25 text-rose-100'
                        : isBest
                          ? 'bg-amber-400/25 text-amber-200'
                          : 'bg-[#0ED3C5]/20 text-cyan-100'
                    }`}
                  >
                    {card.score}
                  </span>
                </div>

                {/* Win Rate + Delta + Synergy Tag Pills */}
                <div className="flex flex-wrap items-center gap-1.5 text-xs font-extrabold">
                  <span className={`rounded-md border px-2 py-0.5 font-extrabold ${tagStyle(card.tag)}`}>
                    {card.badge}
                  </span>
                  <span className="inline-flex items-center gap-1.5 rounded-md bg-white/[0.08] px-2 py-0.5 font-mono tabular-nums text-cyan-200">
                    {card.opggTier !== null && (
                      <span className="text-amber-200">T{card.opggTier} ·</span>
                    )}
                    <span>胜率 {formatRatePct(card.winRate)}</span>
                    <span
                      className={`font-extrabold ${
                        card.deltaWinRate >= 0 ? 'text-emerald-300' : 'text-rose-300'
                      }`}
                    >
                      {formatSignedRatePct(card.deltaWinRate)}
                    </span>
                  </span>
                  <span className="font-mono text-xs font-semibold tabular-nums text-slate-300">
                    {card.games >= 1000 ? `${(card.games / 1000).toFixed(1)}k局` : `${card.games}局`}
                  </span>
                  {card.opggEndorsed && (
                    <span className="rounded-md border border-amber-400/55 bg-amber-500/20 px-1.5 py-0.5 font-mono text-xs font-extrabold text-amber-200">
                      OP
                    </span>
                  )}
                  {card.lowSample && (
                    <span className="rounded-md border border-white/15 bg-white/[0.08] px-1.5 py-0.5 text-xs font-semibold text-slate-200">
                      低样本
                    </span>
                  )}
                </div>

                {/* Rationale */}
                <p className="hud-text-shadow line-clamp-2 text-[13px] leading-snug font-bold text-slate-100">
                  {card.rationale}
                </p>

                {/* Chinese Numerical Effect Description */}
                {card.desc && (
                  <p className="line-clamp-2 rounded-lg border border-white/10 bg-black/40 px-2.5 py-1.5 text-xs leading-snug text-slate-200">
                    {card.desc}
                  </p>
                )}

                {/* Action Footer */}
                <div className="mt-auto flex items-center justify-end pt-1">
                  <span
                    className={`inline-flex items-center gap-1 rounded-full border px-3 py-1 text-xs font-extrabold transition ${
                      isBest
                        ? 'border-amber-300/75 bg-amber-400/20 text-amber-100 group-hover:bg-amber-400/35'
                        : 'border-[#0ED3C5]/45 bg-[#0ED3C5]/15 text-cyan-100 group-hover:border-[#0ED3C5]/75 group-hover:bg-[#0ED3C5]/30'
                    }`}
                  >
                    <Check className="h-3.5 w-3.5" />
                    选这张
                  </span>
                </div>
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
}
