import type { EvaluatedCard, TacticalPlan } from '../types/domain';

interface CardsHudProps {
  plan: TacticalPlan;
  onLockCard: (augmentId: string) => void;
  compactOverlay?: boolean;
}

const VERDICT_STYLE: Record<
  EvaluatedCard['tagType'],
  { label: string; textColor: string; borderColor: string; bg: string }
> = {
  pivot: {
    label: '★ 流派核心',
    textColor: 'text-emerald-300',
    borderColor: 'border-emerald-400/75',
    bg: 'rgba(8, 28, 24, 0.88)',
  },
  synergy: {
    label: '✨ 方案拼图',
    textColor: 'text-cyan-300',
    borderColor: 'border-cyan-400/75',
    bg: 'rgba(8, 24, 34, 0.88)',
  },
  stat_high: {
    label: '✓ 高胜强卡',
    textColor: 'text-green-300',
    borderColor: 'border-green-400/65',
    bg: 'rgba(10, 22, 18, 0.86)',
  },
  neutral: {
    label: '○ 常规过渡',
    textColor: 'text-zinc-200',
    borderColor: 'border-white/20',
    bg: 'rgba(12, 16, 24, 0.82)',
  },
  trap: {
    label: '✕ 方案冲突',
    textColor: 'text-rose-400',
    borderColor: 'border-rose-500/85',
    bg: 'rgba(34, 10, 14, 0.90)',
  },
};

export function CardsHud({ plan, onLockCard, compactOverlay = false }: CardsHudProps) {
  if (plan.evaluatedCards.length === 0) {
    return null;
  }

  const animKey = `${plan.lockedTrack?.id ?? 'std'}-${plan.evaluatedCards.map((c) => c.augmentId).join('-')}`;

  return (
    <div
      key={animKey}
      className={`hex-pop-down w-full select-none hud-text-shadow ${compactOverlay ? 'px-1 py-0.5' : ''}`}
      data-testid="cards-hud"
    >
      {plan.shouldReroll && (
        <div
          className="hex-pulse-amber mb-1 flex h-[26px] items-center justify-center rounded-md border border-amber-400/85 px-3 text-[12px] font-bold tracking-wide text-amber-200"
          style={{ backgroundColor: 'rgba(38, 24, 6, 0.90)' }}
        >
          🎲 三张均低于英雄均值且不合目标流派 · 建议摇骰子重 Roll
        </div>
      )}

      <div
        className={`grid gap-2.5 ${
          plan.evaluatedCards.length === 4 ? 'grid-cols-4' : 'grid-cols-3'
        }`}
      >
        {plan.evaluatedCards.map((card) => {
          const style = VERDICT_STYLE[card.tagType];
          const isBestRank = plan.bestCardId === card.augmentId && card.tagType !== 'trap';
          // Only glow green "最优推荐" when NOT reroll AND card is either a track piece or >= 0% delta!
          const isTrueBest =
            isBestRank &&
            !plan.shouldReroll &&
            (card.tagType === 'pivot' ||
              card.tagType === 'synergy' ||
              card.deltaVsHeroBase >= 0);
          const isFallbackPick = isBestRank && !isTrueBest;

          const deltaPct = (card.deltaVsHeroBase * 100).toFixed(1);
          const wrText =
            card.winRate !== null
              ? `${(card.winRate * 100).toFixed(1)}% (${card.deltaVsHeroBase >= 0 ? '+' : ''}${deltaPct}%)`
              : '';

          const subReason = card.matchedTrackName
            ? card.tagType === 'trap'
              ? `与「${card.matchedTrackName}」冲突`
              : `契合「${card.matchedTrackName}」`
            : card.deltaVsHeroBase < -0.005
              ? '低于英雄平均胜率'
              : card.opggMayhemEndorsed
                ? '双服海斗高胜认证'
                : card.name;

          return (
            <div
              key={card.augmentId}
              onClick={() => onLockCard(card.augmentId)}
              className={`relative overflow-hidden rounded-md border px-2.5 py-1.5 text-white transition-all ${style.borderColor} ${
                isTrueBest ? 'hex-best-glow' : ''
              }`}
              style={{ backgroundColor: style.bg }}
            >
              {isTrueBest && <div className="hex-shimmer-bar absolute inset-x-0 top-0 h-[2px]" />}

              <div className="flex items-center justify-between gap-1.5">
                <div className="flex min-w-0 items-center gap-1.5 truncate">
                  <span className={`shrink-0 text-[13px] font-extrabold tracking-tight ${style.textColor}`}>
                    {style.label}
                  </span>
                  {card.opggMayhemEndorsed && card.tagType !== 'trap' && (
                    <span className="shrink-0 text-[11px]" title="双服海斗认证">
                      🌏
                    </span>
                  )}
                </div>

                {wrText && (
                  <span
                    className={`shrink-0 rounded px-1.5 py-0.5 font-mono text-[11px] font-bold leading-none ${
                      card.deltaVsHeroBase >= 0
                        ? 'bg-emerald-500/20 text-emerald-200'
                        : 'bg-rose-500/25 text-rose-200'
                    }`}
                  >
                    {wrText}
                  </span>
                )}
              </div>

              <div className="mt-1 flex items-center justify-between gap-1 truncate text-[11px] text-zinc-200/95">
                <span className="truncate">{subReason}</span>
                {isTrueBest && (
                  <span className="shrink-0 rounded bg-emerald-400/25 px-1.5 py-0.5 text-[10px] font-bold text-emerald-200">
                    最优推荐
                  </span>
                )}
                {isFallbackPick && (
                  <span className="shrink-0 rounded bg-zinc-600/50 px-1.5 py-0.5 text-[10px] font-semibold text-zinc-300">
                    勉强保底
                  </span>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
