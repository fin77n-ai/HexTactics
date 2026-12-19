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

function rankPillLabel(card: ScoredCardView, isBest: boolean): { text: string; cls: string } {
  if (card.tag === 'trap') {
    return {
      text: '慎选陷阱',
      cls: 'border-rose-500/60 bg-rose-500/20 text-rose-200',
    };
  }
  if (isBest) {
    return {
      text: '#1 必拿',
      cls: 'border-emerald-400/60 bg-emerald-500/20 text-emerald-200',
    };
  }
  if (card.tag === 'synergy' || card.tag === 'pivot' || card.tag === 'best_pivot') {
    return {
      text: '联动',
      cls: 'border-[#0ED3C5]/50 bg-[#0ED3C5]/15 text-[#9DF7F0]',
    };
  }
  return {
    text: card.badge || '可选',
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

  // Zero-Occlusion 60px Card-Top Floating Pill Bar (compactOverlay mode)
  if (compactOverlay) {
    const pillCols =
      cards.length >= 4
        ? 'grid-cols-4'
        : cards.length === 2
          ? 'grid-cols-2'
          : 'grid-cols-3';

    return (
      <div data-testid="cards-hud-compact" className="w-full select-none px-1 py-0.5">
        {/* Ultra-slim floating micro-controls */}
        <div className="mb-1 flex items-center justify-between gap-1.5 px-0.5">
          <div className="flex min-w-0 items-center gap-1.5">
            <span className="hx-frosted-shell hx-frosted-pill inline-flex items-center gap-1 px-2 py-0.5 text-[10px] font-bold text-[#F3EFE6]">
              <Sparkles className="h-2.5 w-2.5 text-[#0ED3C5]" />
              <span className="truncate">{plan.heroName}</span>
            </span>
            {plan.shouldReroll && (
              <span className="hex-pulse-amber inline-flex items-center gap-1 rounded-full border border-amber-400/60 bg-amber-500/20 px-2 py-0.5 text-[10px] font-semibold text-amber-200 backdrop-blur-md">
                <Dices className="h-2.5 w-2.5 text-amber-300" />
                建议换牌
              </span>
            )}
          </div>
          <div className="flex shrink-0 items-center gap-1">
            {onRescan && (
              <button
                type="button"
                onClick={onRescan}
                className="hx-frosted-shell hx-frosted-pill inline-flex items-center gap-1 px-2 py-0.5 text-[10px] font-semibold text-[#9DF7F0] transition hover:border-[#0ED3C5]/50 hover:bg-[#0ED3C5]/15"
                title="重新扫描当前海克斯候选牌"
              >
                <RefreshCw className="h-2.5 w-2.5" />
                换牌重扫
              </button>
            )}
            {onDismissOffer && (
              <button
                type="button"
                onClick={onDismissOffer}
                className="hx-frosted-shell hx-frosted-pill inline-flex items-center gap-0.5 px-2 py-0.5 text-[10px] font-semibold text-slate-300 transition hover:border-rose-400/50 hover:bg-rose-500/15 hover:text-rose-200"
                title="收起当前候选牌评分条"
              >
                <X className="h-2.5 w-2.5" />
                收起
              </button>
            )}
          </div>
        </div>

        {/* 58px Zero-Occlusion Pill Row */}
        <div className={`grid gap-2 ${pillCols}`}>
          {cards.map((card: ScoredCardView) => {
            const isBest = card.score === bestScore && card.tag !== 'trap';
            const rank = rankPillLabel(card, isBest);
            return (
              <button
                key={`${card.slotIndex}-${card.augmentId}`}
                type="button"
                onClick={() => onLockCard(card.augmentId)}
                className={`hex-pop-down hx-frosted-shell hx-pill-card group relative flex flex-col justify-between overflow-hidden rounded-xl border text-left transition duration-150 hover:-translate-y-0.5 ${
                  isBest
                    ? 'hex-best-glow border-emerald-400/70'
                    : card.tag === 'trap'
                      ? 'border-rose-500/60'
                      : 'border-white/16 hover:border-[#0ED3C5]/60'
                }`}
              >
                {/* Top Arcane hairline */}
                <div
                  className={`h-[2px] w-full shrink-0 ${
                    isBest
                      ? 'bg-gradient-to-r from-[#F0D598] via-[#0ED3C5] to-emerald-400'
                      : card.tag === 'trap'
                        ? 'bg-gradient-to-r from-rose-600 via-rose-400 to-rose-600'
                        : rarityTopBorder(card.rarity)
                  }`}
                />

                <div className="flex min-w-0 flex-1 items-center gap-2 px-2 py-1">
                  {/* Left: Official Augment Icon */}
                  <AugmentIcon
                    src={card.iconUrl}
                    name={card.name}
                    rarity={card.rarity}
                    size="sm"
                  />

                  {/* Right: Top stats row + Bottom 1-line micro-reason */}
                  <div className="flex min-w-0 flex-1 flex-col justify-center gap-0.5">
                    <div className="flex min-w-0 items-center justify-between gap-1">
                      <div className="flex min-w-0 items-center gap-1">
                        <span
                          className={`shrink-0 rounded border px-1 py-0 text-[10px] font-extrabold leading-tight ${rank.cls}`}
                        >
                          {rank.text}
                        </span>
                        <span className="hud-text-shadow truncate text-[11px] font-bold text-[#F3EFE6]">
                          {card.name}
                        </span>
                        {card.opggEndorsed && (
                          <span className="shrink-0 rounded border border-amber-400/45 bg-amber-500/15 px-1 py-0 font-mono text-[9px] font-extrabold text-amber-200">
                            OP
                          </span>
                        )}
                      </div>

                      <div className="flex shrink-0 items-center gap-1 font-mono text-[11px] tabular-nums">
                        <span className="font-bold text-[#F3EFE6]">
                          胜率 {formatRatePct(card.winRate)}
                        </span>
                        <span
                          className={`font-extrabold ${
                            card.deltaWinRate >= 0 ? 'text-emerald-300' : 'text-rose-300'
                          }`}
                        >
                          {formatSignedRatePct(card.deltaWinRate)}
                        </span>
                      </div>
                    </div>

                    <div className="truncate whitespace-nowrap text-[11px] leading-tight text-slate-300">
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
    cards.length >= 4
      ? 'grid-cols-2 xl:grid-cols-4'
      : cards.length === 2
        ? 'grid-cols-2'
        : 'grid-cols-1 sm:grid-cols-3';

  return (
    <div className="w-full select-none">
      {/* Floating Top Pill Bar */}
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2 px-0.5">
        <div className="flex flex-wrap items-center gap-2 text-xs text-slate-100">
          <span className="hx-glass-shell inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-bold text-[#F3EFE6]">
            <Sparkles className="h-3.5 w-3.5 text-[#0ED3C5]" />
            <span>{plan.heroName}</span>
            <span className="text-white/25">/</span>
            <span className="text-[#9DF7F0]">
              {plan.activeTrack ? plan.activeTrack.name : '智能最优'}
            </span>
          </span>

          {plan.shouldReroll && (
            <span className="hex-pulse-amber inline-flex items-center gap-1.5 rounded-full border border-amber-400/60 bg-amber-500/15 px-3 py-1 text-xs font-semibold text-amber-200 backdrop-blur-md">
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
              className="hx-glass-shell inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-semibold text-[#9DF7F0] transition hover:border-[#0ED3C5]/50 hover:bg-[#0ED3C5]/15"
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
              className={`inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs font-semibold transition ${
                overlayInteractive
                  ? 'border-emerald-400/50 bg-emerald-500/15 text-emerald-200 hover:bg-emerald-500/25'
                  : 'border-white/10 bg-white/[0.05] text-slate-300 hover:border-white/20'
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
              className="hx-glass-shell inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-xs font-semibold text-slate-300 transition hover:border-rose-400/50 hover:bg-rose-500/15 hover:text-rose-200"
              title="收起当前候选牌评分条"
            >
              <X className="h-3.5 w-3.5" />
              收起
            </button>
          )}
        </div>
      </div>

      {/* Cards Grid */}
      <div className={`grid gap-3 ${gridCols}`}>
        {cards.map((card: ScoredCardView) => {
          const isBest = card.score === bestScore && card.tag !== 'trap';
          return (
            <button
              key={`${card.slotIndex}-${card.augmentId}`}
              type="button"
              onClick={() => onLockCard(card.augmentId)}
              className={`hex-pop-down hx-glass-shell group relative flex flex-col overflow-hidden rounded-2xl text-left transition duration-150 hover:-translate-y-0.5 ${
                isBest
                  ? 'hex-best-glow border-emerald-400/70'
                  : card.tag === 'trap'
                    ? 'border-rose-500/60'
                    : 'border-white/10 hover:border-[#0ED3C5]/55'
              }`}
            >
              {/* Luminous Top Hairline */}
              <div
                className={`h-1 w-full ${
                  isBest
                    ? 'bg-gradient-to-r from-[#F0D598] via-[#0ED3C5] to-emerald-300'
                    : rarityTopBorder(card.rarity)
                }`}
              />

              <div className="flex flex-1 flex-col gap-2 p-3.5">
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
                      {isBest && (
                        <span className="mb-1 inline-flex items-center gap-1 rounded-full border border-emerald-400/50 bg-emerald-500/20 px-2 py-0.5 text-[10px] font-extrabold tracking-wide text-emerald-200">
                          <Sparkles className="h-2.5 w-2.5" />
                          #1 必拿
                        </span>
                      )}
                      <div className="hud-text-shadow truncate text-sm font-bold text-[#F3EFE6]">
                        {card.name}
                      </div>
                    </div>
                  </div>
                  <span
                    className={`shrink-0 rounded-xl px-2 py-0.5 font-mono text-sm font-extrabold tabular-nums ${
                      card.tag === 'trap'
                        ? 'bg-rose-500/20 text-rose-200'
                        : isBest
                          ? 'bg-emerald-500/20 text-emerald-200'
                          : 'bg-[#0ED3C5]/15 text-[#9DF7F0]'
                    }`}
                  >
                    {card.score}
                  </span>
                </div>

                {/* Win Rate + Delta + Synergy Tag Pills */}
                <div className="flex flex-wrap items-center gap-1.5 text-[11px] font-medium">
                  <span className={`rounded-md border px-1.5 py-0.5 font-bold ${tagStyle(card.tag)}`}>
                    {card.badge}
                  </span>
                  <span className="inline-flex items-center gap-1 rounded-md bg-white/[0.05] px-1.5 py-0.5 font-mono tabular-nums text-slate-200">
                    <span>胜率 {formatRatePct(card.winRate)}</span>
                    <span
                      className={`font-bold ${
                        card.deltaWinRate >= 0 ? 'text-emerald-300' : 'text-rose-300'
                      }`}
                    >
                      {formatSignedRatePct(card.deltaWinRate)}
                    </span>
                  </span>
                  <span className="font-mono tabular-nums text-slate-400">
                    {card.games >= 1000 ? `${(card.games / 1000).toFixed(1)}k局` : `${card.games}局`}
                  </span>
                  {card.opggEndorsed && (
                    <span className="rounded-md border border-amber-400/45 bg-amber-500/15 px-1.5 py-0.5 font-mono text-[10px] font-extrabold text-amber-200">
                      OP
                    </span>
                  )}
                  {card.opggTier !== null && (
                    <span className="rounded-md border border-amber-400/35 bg-amber-500/10 px-1.5 py-0.5 font-mono text-[10px] font-bold text-amber-200">
                      T{card.opggTier}
                    </span>
                  )}
                  {card.lowSample && (
                    <span className="rounded-md border border-white/10 bg-white/[0.06] px-1.5 py-0.5 text-[10px] text-slate-300">
                      低样本
                    </span>
                  )}
                </div>

                {/* Rationale */}
                <p className="line-clamp-2 text-xs leading-relaxed text-slate-300">
                  {card.rationale}
                </p>

                {/* Chinese Numerical Effect Description */}
                {card.desc && (
                  <p className="line-clamp-2 rounded-lg border border-white/[0.06] bg-black/30 px-2 py-1 text-[11px] leading-snug text-slate-400">
                    {card.desc}
                  </p>
                )}

                {/* Action Footer */}
                <div className="mt-auto flex items-center justify-end pt-1">
                  <span
                    className={`inline-flex items-center gap-1 rounded-full border px-3 py-1 text-xs font-bold transition ${
                      isBest
                        ? 'border-emerald-400/60 bg-emerald-500/20 text-emerald-100 group-hover:bg-emerald-500/35'
                        : 'border-[#0ED3C5]/35 bg-[#0ED3C5]/10 text-[#9DF7F0] group-hover:border-[#0ED3C5]/70 group-hover:bg-[#0ED3C5]/25'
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
