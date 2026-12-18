import { useMemo, useState } from 'react';
import type { StatsDb, TacticalPlan } from '../types/domain';

interface TacticsDrawerProps {
  plan: TacticalPlan;
  db: StatsDb;
  ownedAugments: string[];
  isDead: boolean;
  currentGold: number;
  collapsed?: boolean;
  byokAdvice?: string | null;
  selectedTrackId?: string | null;
  onSelectTrack?: (trackId: string | null) => void;
  onSelectHero?: (heroId: string) => void;
  onToggleCollapse?: () => void;
  onRemoveAugment?: (augId: string) => void;
}

const OPACITY_LEVELS = [
  { alpha: 0.72, label: '72%' },
  { alpha: 0.84, label: '84%' },
  { alpha: 0.94, label: '94%' },
] as const;

const STAGE_STEPS: Array<{ stage: 1 | 2 | 3; short: string }> = [
  { stage: 1, short: '阶段1 找核' },
  { stage: 2, short: '阶段2 联动' },
  { stage: 3, short: '阶段3 反制' },
];

function shortTrackLabel(name: string): string {
  const cut = name.split('·')[0].replace(/流$/, '');
  return cut.length > 6 ? cut.slice(0, 6) : cut;
}

export function TacticsDrawer({
  plan,
  db,
  ownedAugments,
  isDead,
  currentGold,
  collapsed = false,
  byokAdvice = null,
  selectedTrackId = null,
  onSelectTrack,
  onSelectHero,
  onToggleCollapse,
  onRemoveAugment,
}: TacticsDrawerProps) {
  const [opacityIdx, setOpacityIdx] = useState(1);
  const [pickingHero, setPickingHero] = useState(false);
  const currentOpacity = OPACITY_LEVELS[opacityIdx];

  const heroOptions = useMemo(
    () => Object.entries(db.heroesAll).sort((a, b) => a[1].rank - b[1].rank),
    [db.heroesAll],
  );

  const cycleOpacity = () => {
    setOpacityIdx((i) => (i + 1) % OPACITY_LEVELS.length);
  };

  if (collapsed) {
    return (
      <button
        type="button"
        onClick={onToggleCollapse}
        className="hud-text-shadow hex-slide-in flex h-[30px] min-w-[112px] cursor-pointer items-center justify-center rounded-md border border-amber-400/45 px-3 text-[13px] font-bold text-amber-100"
        style={{ backgroundColor: `rgba(9, 14, 24, ${currentOpacity.alpha})` }}
        data-testid="tactics-drawer-collapsed"
      >
        海斗参谋 [Alt+E]
      </button>
    );
  }

  const starterText = plan.mayhemProfile?.starterBuilds?.[0]?.join(' + ') ?? '';
  const bootText = plan.mayhemProfile?.recommendedBoots?.[0] ?? '';
  const spellsText = plan.mayhemProfile?.summonerSpells?.join(' / ') ?? '';
  const skillText = plan.mayhemProfile?.skillOrder ?? '';
  const tierText = plan.mayhemProfile ? `T${plan.mayhemProfile.mayhemTier}` : '';

  const coreNames = plan.coreItemIds.map((id, idx) => ({
    idx: idx + 1,
    name: db.itemMetadata[id]?.name ?? id,
  }));
  const flexNames = plan.flexItemIds
    .slice(0, 3)
    .map((id) => db.itemMetadata[id]?.name ?? id);
  const blockedNames = plan.blockedItemIds.map(
    (id) => db.itemMetadata[id]?.name ?? id,
  );

  const buyNames = plan.shoppingPlan.recommendedBuys.map((b) => b.name).join(' + ');

  // Build target augment shopping list for the active track (or OP.GG top augments in standard mode)
  const targetAugmentChips: Array<{ id: string; name: string; isPivot: boolean; owned: boolean }> =
    plan.lockedTrack
      ? [
          ...plan.lockedTrack.pivot_augment_ids.map((id) => ({
            id,
            name: db.augments[id]?.name ?? id,
            isPivot: true,
            owned: ownedAugments.includes(id),
          })),
          ...plan.lockedTrack.synergy_augment_ids.slice(0, 4).map((id) => ({
            id,
            name: db.augments[id]?.name ?? id,
            isPivot: false,
            owned: ownedAugments.includes(id),
          })),
        ]
      : (plan.mayhemProfile?.opggTopAugmentNames ?? []).slice(0, 4).map((name, idx) => {
          const id = plan.mayhemProfile?.opggTopAugmentIds[idx] ?? name;
          return {
            id,
            name,
            isPivot: idx === 0,
            owned: ownedAugments.includes(id),
          };
        });

  const activeTrackId = selectedTrackId ?? plan.lockedTrack?.id ?? null;

  return (
    <aside
      key={plan.heroId}
      className="hud-text-shadow hex-slide-in relative w-[350px] max-h-fit select-none overflow-hidden rounded-lg border border-amber-400/40 text-zinc-100"
      style={{ backgroundColor: `rgba(9, 14, 24, ${currentOpacity.alpha})` }}
      data-testid="tactics-drawer"
    >
      {/* Animated Hextech Top Shimmer Bar */}
      <div className="hex-shimmer-bar h-[3px] w-full" />

      <div className="space-y-2.5 px-3.5 py-3">
        {/* Header: Large 18px Hero Name + Tier + Skill Order + Hotkey Hints */}
        <div className="flex items-start justify-between gap-2 border-b border-white/12 pb-2">
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              {onSelectHero && pickingHero ? (
                <select
                  value={plan.heroId}
                  onChange={(e) => {
                    onSelectHero(e.target.value);
                    setPickingHero(false);
                  }}
                  onBlur={() => setPickingHero(false)}
                  className="max-w-[160px] rounded border border-white/25 bg-zinc-900 px-1.5 py-0.5 text-[14px] text-white"
                >
                  {heroOptions.map(([id, h]) => (
                    <option key={id} value={id}>
                      {h.name}
                    </option>
                  ))}
                </select>
              ) : (
                <button
                  type="button"
                  onClick={() => onSelectHero && setPickingHero((v) => !v)}
                  className={`truncate text-[18px] font-extrabold tracking-tight text-white ${
                    onSelectHero ? 'cursor-pointer hover:text-amber-200' : ''
                  }`}
                >
                  {plan.heroName}
                </button>
              )}
              {tierText && (
                <span className="shrink-0 rounded bg-amber-400/25 px-1.5 py-0.5 text-[12px] font-extrabold text-amber-300">
                  {tierText}
                </span>
              )}
              {skillText && (
                <span className="shrink-0 font-mono text-[13px] font-bold text-cyan-200">
                  {skillText}
                </span>
              )}
            </div>
            {spellsText && (
              <div className="mt-0.5 text-[12px] text-zinc-300">
                召唤师技能：{spellsText}
              </div>
            )}
          </div>

          <div className="flex shrink-0 flex-col items-end gap-1 text-[10px] text-zinc-400">
            <div className="flex items-center gap-1">
              <button
                type="button"
                onClick={cycleOpacity}
                className="cursor-pointer rounded bg-white/10 px-1.5 py-0.5 hover:bg-white/15"
              >
                {currentOpacity.label}
              </button>
              <span className="rounded bg-white/10 px-1.5 py-0.5 text-zinc-300">Alt+H 隐</span>
            </div>
            <span className="rounded bg-cyan-500/20 px-1.5 py-0.5 font-semibold text-cyan-200">
              Alt+X 切流派
            </span>
          </div>
        </div>

        {/* Selectable Comp Plan Bar (Standard + Top 3 Hero-Matched CompTracks) */}
        <div className="grid grid-cols-4 gap-1">
          <button
            type="button"
            onClick={() => onSelectTrack?.(null)}
            className={`cursor-pointer truncate rounded px-1.5 py-1 text-[11px] font-bold transition-all ${
              activeTrackId === null
                ? 'border border-amber-400/80 bg-amber-500/25 text-amber-100'
                : 'border border-white/10 bg-white/5 text-zinc-400 hover:bg-white/10'
            }`}
          >
            常规高胜
          </button>
          {plan.recommendedTracks.map((t) => {
            const isSel = activeTrackId === t.id;
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => onSelectTrack?.(t.id)}
                title={`${t.name}：${t.archetype_hint}`}
                className={`cursor-pointer truncate rounded px-1.5 py-1 text-[11px] font-bold transition-all ${
                  isSel
                    ? 'border border-cyan-400/85 bg-cyan-500/25 text-cyan-100'
                    : 'border border-white/10 bg-white/5 text-zinc-300 hover:bg-white/10'
                }`}
              >
                {shortTrackLabel(t.name)}
              </button>
            );
          })}
        </div>

        {/* Active Comp Gameplan Box: How to play + Target Augments to fish for */}
        <div
          key={plan.lockedTrack?.id ?? 'standard-plan'}
          className="hex-slide-in rounded-md border border-cyan-400/30 bg-cyan-950/35 px-3 py-2"
        >
          <div className="flex items-center justify-between gap-2">
            <span className="truncate text-[14px] font-extrabold text-cyan-200">
              {plan.lockedTrack ? `🎯 ${plan.lockedTrack.name}` : '🎯 常规高胜率方案'}
            </span>
            <span className="shrink-0 text-[11px] font-semibold text-emerald-300">
              {STAGE_STEPS[plan.stage - 1]?.short}
            </span>
          </div>

          {/* Core mechanism ("靠什么玩") */}
          <div className="mt-1 text-[12px] leading-snug text-amber-100/95">
            {plan.lockedTrack
              ? `玩法核心：${plan.lockedTrack.archetype_hint}`
              : '玩法核心：按国服 1566 万场最高胜率三件套打正面，优拿高胜单卡或按 Alt+X 指定特种流派。'}
          </div>
          {plan.lockedTrack?.skill_priority_note && (
            <div className="mt-0.5 text-[11px] text-zinc-200/90">
              ⚡ {plan.lockedTrack.skill_priority_note}
            </div>
          )}

          {/* Target Augments to look for in this Comp */}
          {targetAugmentChips.length > 0 && (
            <div className="mt-2">
              <div className="mb-1 text-[11px] font-semibold text-zinc-300">
                {plan.lockedTrack ? '本流派建议找的海克斯：' : '本英雄高胜率推荐海克斯：'}
              </div>
              <div className="flex flex-wrap gap-1">
                {targetAugmentChips.map((chip) => (
                  <span
                    key={chip.id}
                    className={`rounded border px-1.5 py-0.5 text-[11px] font-semibold ${
                      chip.owned
                        ? 'border-emerald-400/80 bg-emerald-500/25 text-emerald-200'
                        : chip.isPivot
                          ? 'border-amber-400/70 bg-amber-500/20 text-amber-200'
                          : 'border-cyan-400/40 bg-cyan-500/15 text-cyan-100'
                    }`}
                  >
                    {chip.owned ? '✓ ' : chip.isPivot ? '★ ' : ''}
                    {chip.name}
                  </span>
                ))}
              </div>
            </div>
          )}

          {/* Owned Augments */}
          {ownedAugments.length > 0 && (
            <div className="mt-1.5 border-t border-white/10 pt-1.5 text-[11px] text-zinc-300">
              已持有：
              {ownedAugments.map((id, i) => (
                <span key={id}>
                  {i > 0 && ' · '}
                  <button
                    type="button"
                    onClick={() => onRemoveAugment?.(id)}
                    className="cursor-pointer font-semibold text-emerald-200 hover:text-rose-300"
                  >
                    {db.augments[id]?.name ?? id}
                  </button>
                </span>
              ))}
            </div>
          )}
        </div>

        {/* 0:00 Starter & Boots */}
        {(starterText || bootText) && (
          <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[12px] text-zinc-200">
            {starterText && (
              <span>
                <span className="text-zinc-400">出门：</span>
                {starterText}
              </span>
            )}
            {bootText && (
              <span>
                <span className="text-zinc-400">鞋：</span>
                {bootText}
              </span>
            )}
          </div>
        )}

        {/* Ordered Core Build + Flex */}
        <div className="space-y-1.5">
          <div className="flex flex-wrap items-center gap-1">
            <span className="text-[12px] font-semibold text-zinc-400">核心</span>
            {coreNames.map((item, i) => (
              <span key={item.idx} className="flex items-center gap-1">
                {i > 0 && <span className="text-[12px] text-amber-400">→</span>}
                <span className="rounded border border-white/15 bg-white/10 px-2 py-0.5 text-[13px] font-bold text-white">
                  {item.idx}.{item.name}
                </span>
              </span>
            ))}
          </div>
          {flexNames.length > 0 && (
            <div className="truncate text-[12px] text-zinc-300">
              <span className="text-zinc-400">补位：</span>
              {flexNames.join(' / ')}
            </div>
          )}
        </div>

        {/* Pulsing Conditional Alerts */}
        {plan.counterAlerts.map((alert) => {
          const recItems = alert.recommendedItemIds
            .slice(0, 2)
            .map((id) => db.itemMetadata[id]?.name ?? id)
            .join(' / ');
          return (
            <div
              key={alert.id}
              className="hex-pulse-amber rounded-md border border-amber-400/80 bg-amber-950/60 px-3 py-1.5 text-[13px] font-bold text-amber-200"
            >
              ⚠ {alert.badge} → {recItems}
            </div>
          );
        })}

        {blockedNames.length > 0 && (
          <div className="rounded-md border border-rose-500/70 bg-rose-950/60 px-3 py-1.5 text-[12px] font-bold text-rose-200">
            ⛔ 本流派避坑勿出：{blockedNames.join(' / ')}
          </div>
        )}

        {plan.lateGameDecayWarning && (
          <div className="text-[12px] text-amber-200/90">
            ⏱ {plan.lateGameDecayWarning}
          </div>
        )}

        {isDead && (
          <div className="hex-pulse-amber hex-slide-in rounded-md border border-amber-300/85 bg-amber-950/70 px-3 py-2 text-[13px] font-bold text-amber-100">
            <div>
              🛒 泉水 {Math.floor(currentGold)}G 立刻买：{buyNames || '暂存金币'}
            </div>
            {plan.shoppingPlan.targetItemId && (
              <div className="mt-0.5 text-[12px] font-normal text-amber-200/90">
                差 {plan.shoppingPlan.remainingGoldToFinish}G 合成 {plan.shoppingPlan.targetItemName}
              </div>
            )}
          </div>
        )}

        {byokAdvice && (
          <div className="border-t border-white/10 pt-1.5 text-[12px] leading-relaxed text-cyan-100">
            💡 {byokAdvice}
          </div>
        )}
      </div>
    </aside>
  );
}
