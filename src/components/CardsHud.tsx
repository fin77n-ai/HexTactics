import { Lock, RefreshCw, ScanSearch, Sparkles, Unlock } from 'lucide-react';
import type { CardTag, ScoredCardView, TacticalPlanView } from '../types/session';
import { rarityTopBorder } from './GameIcons';

interface CardsHudProps {
  plan: TacticalPlanView;
  overlayInteractive: boolean;
  onLockCard: (augmentId: string) => void;
  onToggleInteractive?: () => void;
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
  onSimulateDeal,
  compactOverlay = false,
}: CardsHudProps) {
  const cards = plan.scoredCards;
  if (cards.length === 0) {
    if (compactOverlay) return null;
    return (
      <div className="flex min-h-[156px] w-full flex-col items-center justify-center gap-2.5 rounded-xl border border-dashed border-[#C8AA6E]/30 bg-[#090D16]/85 px-4 py-6 text-center">
        <div className="flex h-9 w-9 items-center justify-center rounded-lg border border-[#0AC8B9]/30 bg-[#0AC8B9]/10 text-[#0AC8B9]">
          <ScanSearch className="h-4 w-4" />
        </div>
        <div className="space-y-0.5">
          <p className="text-xs font-semibold text-[#F0E6D2]">等待海克斯发牌识别…</p>
          <p className="text-[11px] text-slate-400">
            实时对局中检测到选牌界面后将自动弹出评分，或点击下方按钮立即演练
          </p>
        </div>
        {onSimulateDeal && (
          <button
            type="button"
            onClick={onSimulateDeal}
            className="inline-flex items-center gap-1.5 rounded-md border border-[#0AC8B9]/45 bg-[#0AC8B9]/15 px-3 py-1.5 text-xs font-semibold text-[#8FF6ED] transition hover:bg-[#0AC8B9]/25"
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
    <div className={`w-full select-none ${compactOverlay ? 'px-1 py-0.5' : ''}`}>
      <div className={`${compactOverlay ? 'mb-1' : 'mb-2'} flex flex-wrap items-center justify-between gap-2 px-0.5`}>
        <div className="flex flex-wrap items-center gap-2 text-[11px] text-[#C8D4E6]">
          <span className="inline-flex items-center gap-1.5 rounded-md border border-[#C8AA6E]/40 bg-[#090D16]/[0.96] px-2.5 py-0.5 font-semibold text-[#F0E6D2]">
            <Sparkles className="h-3 w-3 text-[#0AC8B9]" />
            {plan.heroName} · {plan.activeTrack ? plan.activeTrack.name : '常规高胜'}
          </span>
          {plan.shouldReroll && (
            <span className="hex-pulse-amber inline-flex items-center gap-1 rounded-md border border-amber-400/70 bg-amber-500/20 px-2.5 py-0.5 font-semibold text-amber-200">
              <RefreshCw className="h-3 w-3" />
              建议刷新：{plan.rerollReason}
            </span>
          )}
        </div>

        <button
          type="button"
          onClick={onToggleInteractive}
          className={`inline-flex items-center gap-1 rounded-md border px-2 py-0.5 text-[10px] font-semibold transition ${
            overlayInteractive
              ? 'border-emerald-400/60 bg-emerald-500/20 text-emerald-200'
              : 'border-slate-600/60 bg-[#090D16]/[0.96] text-slate-300 hover:border-[#C8AA6E]/50'
          }`}
          title="按 Ctrl+Alt+C 切换悬浮窗鼠标穿透/可点击状态"
        >
          {overlayInteractive ? (
            <>
              <Unlock className="h-3 w-3" />
              Ctrl+Alt+C 交互解锁
            </>
          ) : (
            <>
              <Lock className="h-3 w-3" />
              穿透防误触
            </>
          )}
        </button>
      </div>

      <div className={`grid ${compactOverlay ? 'gap-1.5' : 'gap-2.5'} ${gridCols}`}>
        {cards.map((card: ScoredCardView) => {
          const isBest = card.score === bestScore && card.tag !== 'trap';
          const deltaPrefix = card.deltaWinRate >= 0 ? '+' : '';
          return (
            <button
              key={`${card.slotIndex}-${card.augmentId}`}
              type="button"
              onClick={() => onLockCard(card.augmentId)}
              className={`hex-pop-down group relative flex flex-col overflow-hidden rounded-lg border bg-[#090D16]/[0.96] text-left transition hover:-translate-y-0.5 ${
                isBest
                  ? 'hex-best-glow border-emerald-400/75'
                  : card.tag === 'trap'
                    ? 'border-rose-500/70'
                    : 'border-[#C8AA6E]/30 hover:border-[#0AC8B9]/60'
              }`}
            >
              <div className={`h-1 w-full ${rarityTopBorder(card.rarity)}`} />
              <div className={`flex flex-1 flex-col ${compactOverlay ? 'gap-1 p-1.5' : 'gap-1.5 p-2.5'}`}>
                <div className="flex items-start justify-between gap-1.5">
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="rounded border border-white/15 bg-white/10 px-1 py-0.5 font-mono text-[10px] font-bold tabular-nums text-[#F0E6D2]">
                        Ctrl+Alt+{card.slotIndex + 1}
                      </span>
                      <span className="hud-text-shadow truncate text-xs font-bold text-[#F0E6D2]">
                        {card.name}
                      </span>
                    </div>
                  </div>
                  <span
                    className={`shrink-0 rounded-md px-1.5 py-0.5 font-mono text-xs font-extrabold tabular-nums ${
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

                <div className="flex flex-wrap items-center gap-1 text-[10px]">
                  <span className={`rounded border px-1.5 py-0.5 font-semibold ${tagStyle(card.tag)}`}>
                    {card.badge}
                  </span>
                  <span
                    className={`font-mono font-semibold tabular-nums ${
                      card.deltaWinRate >= 0 ? 'text-emerald-300' : 'text-rose-300'
                    }`}
                  >
                    {deltaPrefix}
                    {card.deltaWinRate.toFixed(1)}%
                  </span>
                  <span className="font-mono tabular-nums text-slate-400">
                    WR {card.winRate.toFixed(1)}%
                  </span>
                  {card.opggTier !== null && (
                    <span className="rounded border border-amber-400/40 bg-amber-500/10 px-1 py-0.5 font-mono text-[9px] tabular-nums text-amber-200">
                      OP.GG T{card.opggTier}
                    </span>
                  )}
                  {card.lowSample && (
                    <span className="rounded border border-slate-500/40 bg-slate-700/40 px-1 py-0.5 text-[9px] text-slate-300">
                      低样本
                    </span>
                  )}
                </div>

                {compactOverlay ? (
                  <p className="truncate text-[10px] leading-tight text-slate-300/95">
                    {card.rationale}
                  </p>
                ) : (
                  <p className="line-clamp-2 text-[11px] leading-snug text-slate-300/90">
                    {card.rationale}
                  </p>
                )}
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
}
