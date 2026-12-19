import {
  Check,
  Dices,
  Lock,
  MousePointerClick,
  RefreshCw,
  ScanSearch,
  Sparkles,
  X,
} from 'lucide-react';
import type { CardTag, ScoredCardView, TacticalPlanView } from '../types/session';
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

  const gridCols = compactOverlay
    ? cards.length >= 4
      ? 'grid-cols-4'
      : cards.length === 2
        ? 'grid-cols-2'
        : 'grid-cols-3'
    : cards.length >= 4
      ? 'grid-cols-2 xl:grid-cols-4'
      : cards.length === 2
        ? 'grid-cols-2'
        : 'grid-cols-1 sm:grid-cols-3';
  const bestScore = Math.max(...cards.map((c) => c.score));

  return (
    <div className={`w-full select-none ${compactOverlay ? 'px-1.5 py-1' : ''}`}>
      {/* Floating Top Pill Bar */}
      <div
        className={`${
          compactOverlay ? 'mb-1.5' : 'mb-3'
        } flex flex-wrap items-center justify-between gap-2 px-0.5`}
      >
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

          {!compactOverlay && onToggleInteractive && (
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
      <div className={`grid ${compactOverlay ? 'gap-2' : 'gap-3'} ${gridCols}`}>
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
                    ? 'bg-gradient-to-r from-emerald-400 via-[#0ED3C5] to-emerald-300'
                    : rarityTopBorder(card.rarity)
                }`}
              />

              <div className={`flex flex-1 flex-col ${compactOverlay ? 'gap-1.5 p-2.5' : 'gap-2 p-3.5'}`}>
                {/* Card Title & Score */}
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0 flex-1">
                    {isBest && (
                      <span className="mb-1 inline-flex items-center gap-1 rounded-full border border-emerald-400/50 bg-emerald-500/20 px-2 py-0.5 text-[10px] font-extrabold tracking-wide text-emerald-200">
                        <Sparkles className="h-2.5 w-2.5" />
                        S+ 最优推荐
                      </span>
                    )}
                    <div className="hud-text-shadow truncate text-sm font-bold text-[#F3EFE6]">
                      {card.name}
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
