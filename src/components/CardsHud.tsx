import { Check, Lock, MousePointerClick, RefreshCw, ScanSearch, Sparkles, X } from 'lucide-react';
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
      return 'border-emerald-400/70 bg-emerald-500/20 text-emerald-200';
    case 'pivot':
    case 'synergy':
      return 'border-cyan-400/60 bg-cyan-500/15 text-cyan-200';
    case 'stat_high':
      return 'border-amber-400/60 bg-amber-500/15 text-amber-200';
    case 'quest':
      return 'border-fuchsia-400/60 bg-fuchsia-500/15 text-fuchsia-200';
    case 'trap':
      return 'border-rose-500/70 bg-rose-500/20 text-rose-200';
    default:
      return 'border-slate-500/50 bg-slate-600/20 text-slate-200';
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
      <div className="flex min-h-[168px] w-full flex-col items-center justify-center gap-3 rounded-xl border border-dashed border-[#C8AA6E]/35 bg-[#090D16]/85 px-5 py-6 text-center">
        <div className="flex h-10 w-10 items-center justify-center rounded-lg border border-[#0AC8B9]/35 bg-[#0AC8B9]/10 text-[#0AC8B9]">
          <ScanSearch className="h-5 w-5" />
        </div>
        <div className="space-y-1">
          <p className="text-base font-bold text-[#F0E6D2]">等待海克斯发牌识别…</p>
          <p className="text-sm text-slate-300">
            实时对局中检测到选牌界面后将自动弹出评分，或点击下方按钮立即演练
          </p>
        </div>
        {onSimulateDeal && (
          <button
            type="button"
            onClick={onSimulateDeal}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[#0AC8B9]/50 bg-[#0AC8B9]/20 px-4 py-2 text-sm font-bold text-[#8FF6ED] transition hover:bg-[#0AC8B9]/30"
          >
            <Sparkles className="h-4 w-4" />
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
      <div className={`${compactOverlay ? 'mb-1.5' : 'mb-2.5'} flex flex-wrap items-center justify-between gap-2 px-0.5`}>
        <div className="flex flex-wrap items-center gap-2 text-xs text-[#F1F5F9]">
          <span className="inline-flex items-center gap-1.5 rounded-md border border-[#C8AA6E]/45 bg-[#090D16]/[0.96] px-3 py-1 text-sm font-bold text-[#F0E6D2]">
            <Sparkles className="h-3.5 w-3.5 text-[#0AC8B9]" />
            {plan.heroName} · {plan.activeTrack ? plan.activeTrack.name : '智能最优'}
          </span>
          {plan.shouldReroll && (
            <span className="hex-pulse-amber inline-flex items-center gap-1.5 rounded-md border border-amber-400/75 bg-amber-500/20 px-3 py-1 text-xs font-bold text-[#FDE68A]">
              🎲 建议换牌：{plan.rerollReason}
            </span>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {onRescan && (
            <button
              type="button"
              onClick={onRescan}
              className="inline-flex items-center gap-1 rounded-md border border-[#0AC8B9]/50 bg-[#0AC8B9]/15 px-2.5 py-1 text-xs font-semibold text-[#8FF6ED] transition hover:bg-[#0AC8B9]/25"
              title="重新扫描当前海克斯候选牌"
            >
              <RefreshCw className="h-3.5 w-3.5" />
              🔄 换牌重扫
            </button>
          )}

          {!compactOverlay && onToggleInteractive && (
            <button
              type="button"
              onClick={onToggleInteractive}
              className={`inline-flex items-center gap-1 rounded-md border px-2.5 py-1 text-xs font-semibold transition ${
                overlayInteractive
                  ? 'border-emerald-400/65 bg-emerald-500/20 text-emerald-200 hover:bg-emerald-500/30'
                  : 'border-slate-500/60 bg-[#090D16]/[0.96] text-slate-200 hover:border-[#C8AA6E]/60'
              }`}
              title="切换悬浮窗可点击 / 鼠标穿透状态"
            >
              {overlayInteractive ? (
                <>
                  <MousePointerClick className="h-3.5 w-3.5" />
                  🖱️ 可点击
                </>
              ) : (
                <>
                  <Lock className="h-3.5 w-3.5" />
                  🔒 已穿透
                </>
              )}
            </button>
          )}

          {onDismissOffer && (
            <button
              type="button"
              onClick={onDismissOffer}
              className="inline-flex items-center gap-1 rounded-md border border-white/15 bg-[#090D16]/[0.96] px-2.5 py-1 text-xs font-semibold text-slate-200 transition hover:border-rose-400/60 hover:bg-rose-500/15 hover:text-rose-200"
              title="收起当前候选牌评分条"
            >
              <X className="h-3.5 w-3.5" />
              ✕ 收起
            </button>
          )}
        </div>
      </div>

      <div className={`grid ${compactOverlay ? 'gap-2' : 'gap-3'} ${gridCols}`}>
        {cards.map((card: ScoredCardView) => {
          const isBest = card.score === bestScore && card.tag !== 'trap';
          return (
            <button
              key={`${card.slotIndex}-${card.augmentId}`}
              type="button"
              onClick={() => onLockCard(card.augmentId)}
              className={`hex-pop-down group relative flex flex-col overflow-hidden rounded-xl border bg-[#090D16]/[0.97] text-left transition hover:-translate-y-0.5 ${
                isBest
                  ? 'hex-best-glow border-emerald-400/80'
                  : card.tag === 'trap'
                    ? 'border-rose-500/75'
                    : 'border-[#C8AA6E]/35 hover:border-[#0AC8B9]/70'
              }`}
            >
              <div className={`h-1.5 w-full ${rarityTopBorder(card.rarity)}`} />
              <div className={`flex flex-1 flex-col ${compactOverlay ? 'gap-1.5 p-2.5' : 'gap-2 p-3'}`}>
                <div className="flex items-start justify-between gap-2">
                  <span className="hud-text-shadow truncate text-base font-bold text-[#F0E6D2]">
                    {card.name}
                  </span>
                  <span
                    className={`shrink-0 rounded-md px-2 py-0.5 font-mono text-sm font-extrabold tabular-nums ${
                      card.tag === 'trap'
                        ? 'bg-rose-500/25 text-rose-200'
                        : isBest
                          ? 'bg-emerald-500/25 text-emerald-200'
                          : 'bg-[#0AC8B9]/20 text-[#8FF6ED]'
                    }`}
                  >
                    {card.score}
                  </span>
                </div>

                <div className="flex flex-wrap items-center gap-1.5 text-xs font-medium">
                  <span className={`rounded border px-2 py-0.5 font-bold ${tagStyle(card.tag)}`}>
                    {card.badge}
                  </span>
                  <span
                    className={`font-mono font-bold tabular-nums ${
                      card.deltaWinRate >= 0 ? 'text-emerald-300' : 'text-rose-300'
                    }`}
                  >
                    {formatSignedRatePct(card.deltaWinRate)}
                  </span>
                  <span className="font-mono tabular-nums text-slate-300">
                    胜率 {formatRatePct(card.winRate)}
                  </span>
                  <span className="font-mono tabular-nums text-slate-400">
                    {card.games >= 1000 ? `${(card.games / 1000).toFixed(1)}k局` : `${card.games}局`}
                  </span>
                  {card.opggTier !== null && (
                    <span className="rounded border border-amber-400/45 bg-amber-500/15 px-1.5 py-0.5 font-mono text-xs tabular-nums text-[#FDE68A]">
                      OP.GG T{card.opggTier}
                    </span>
                  )}
                  {card.lowSample && (
                    <span className="rounded border border-slate-500/50 bg-slate-700/40 px-1.5 py-0.5 text-xs text-slate-200">
                      低样本
                    </span>
                  )}
                </div>

                <p className={`${compactOverlay ? 'line-clamp-2' : 'line-clamp-2'} text-sm leading-snug text-[#F1F5F9]`}>
                  {card.rationale}
                </p>

                <div className="mt-auto flex items-center justify-end pt-1">
                  <span className="inline-flex items-center gap-1 rounded-md border border-[#0AC8B9]/40 bg-[#0AC8B9]/15 px-2.5 py-0.5 text-xs font-bold text-[#8FF6ED] opacity-80 transition group-hover:border-emerald-400/70 group-hover:bg-emerald-500/25 group-hover:text-emerald-100 group-hover:opacity-100">
                    <Check className="h-3.5 w-3.5" />
                    点击选此卡 ✓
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
