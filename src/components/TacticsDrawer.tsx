import {
  AlertTriangle,
  ChevronDown,
  ChevronUp,
  Coins,
  Lock,
  Plus,
  Search,
  ShoppingBag,
  Sparkles,
  Swords,
  Unlock,
} from 'lucide-react';
import { useMemo, useState } from 'react';
import { filterAugments, filterHeroes, type RarityFilter } from '../bridge/catalogHelpers';
import type {
  CatalogSnapshot,
  RatingBand,
  SessionProjection,
} from '../types/session';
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
  onSelectHero: (heroId: string) => void;
  onSetBand: (band: RatingBand) => void;
  onSelectTrack: (trackId: string | null) => void;
  onLockAugment: (augmentId: string) => void;
  onRemoveAugment: (augmentId: string) => void;
  onToggleInteractive?: () => void;
  compactOverlay?: boolean;
}

export function TacticsDrawer({
  projection,
  catalog,
  collapsed = false,
  onToggleCollapse,
  onSelectHero,
  onSetBand,
  onSelectTrack,
  onLockAugment,
  onRemoveAugment,
  onToggleInteractive,
  compactOverlay = false,
}: TacticsDrawerProps) {
  const { state, plan, ui } = projection;
  const [heroPickerOpen, setHeroPickerOpen] = useState(false);
  const [heroQuery, setHeroQuery] = useState('');
  const [heroRolePill, setHeroRolePill] = useState<HeroRolePill>('all');
  const [augPickerOpen, setAugPickerOpen] = useState(false);
  const [augQuery, setAugQuery] = useState('');
  const [augRarityPill, setAugRarityPill] = useState<RarityFilter>('all');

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

  const stageMax = Math.max(4, state.stage);

  return (
    <aside
      className={`hex-slide-in relative w-[356px] rounded-xl border border-[#C8AA6E]/40 bg-[#090D16]/[0.96] text-[#F0E6D2] shadow-2xl ${
        compactOverlay ? 'max-h-screen overflow-y-auto' : 'overflow-visible'
      }`}
    >
      <div className="hex-shimmer-bar h-0.5 w-full rounded-t-xl" />

      {/* Header */}
      <div className="flex items-center justify-between gap-2 border-b border-white/10 px-3 py-2.5">
        <div className="flex min-w-0 items-center gap-2.5">
          <button
            type="button"
            onClick={() => setHeroPickerOpen((v) => !v)}
            className="group relative shrink-0"
            title="点击搜索切换英雄"
          >
            <GameAvatar src={plan.heroIconUrl} name={plan.heroName} size="md" />
            <span className="absolute -right-1 -bottom-1 rounded bg-[#090D16] px-1 text-[9px] text-[#0AC8B9] ring-1 ring-[#0AC8B9]/50">
              换
            </span>
          </button>

          <div className="min-w-0">
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => setHeroPickerOpen((v) => !v)}
                className="truncate text-sm font-bold text-[#F0E6D2] hover:text-[#0AC8B9]"
              >
                {plan.heroName}
              </button>
              <span className="rounded border border-[#0AC8B9]/40 bg-[#0AC8B9]/15 px-1.5 py-0.5 text-[10px] font-semibold text-[#8FF6ED]">
                {plan.damageProfile}
              </span>
            </div>
            <div className="flex items-center gap-2 text-[11px] tabular-nums text-slate-400">
              <span>基准 WR {plan.heroBaseWinRate.toFixed(1)}%</span>
              <span>·</span>
              <span className="font-mono text-amber-300">{state.board.currentGold}G</span>
            </div>
          </div>
        </div>

        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => onSetBand(state.band === 'all' ? 'top' : 'all')}
            className="rounded border border-[#C8AA6E]/40 bg-[#101828] px-1.5 py-1 text-[10px] font-semibold text-[#F0E6D2] hover:border-[#0AC8B9]"
            title="切换全分段 / Top 5% 胜率样本"
          >
            {state.band === 'top' ? 'Top 5%' : 'All'}
          </button>

          <button
            type="button"
            onClick={onToggleInteractive}
            className={`rounded border p-1 transition ${
              ui.overlayInteractive
                ? 'border-emerald-400/60 bg-emerald-500/20 text-emerald-200'
                : 'border-slate-600/60 bg-[#101828] text-slate-300'
            }`}
            title="Ctrl+Alt+C 切换鼠标穿透 / 可点击"
          >
            {ui.overlayInteractive ? <Unlock className="h-3.5 w-3.5" /> : <Lock className="h-3.5 w-3.5" />}
          </button>

          {onToggleCollapse && (
            <button
              type="button"
              onClick={onToggleCollapse}
              className="rounded border border-white/10 bg-[#101828] p-1 text-slate-300 hover:text-white"
              title="Ctrl+Alt+T 折叠/展开抽屉"
            >
              {collapsed ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronUp className="h-3.5 w-3.5" />}
            </button>
          )}
        </div>
      </div>

      {/* Searchable + Mouse-Only Hero Picker Popover */}
      {heroPickerOpen && (
        <div className="absolute top-14 right-3 left-3 z-30 rounded-lg border border-[#C8AA6E]/55 bg-[#090D16] p-2.5 shadow-2xl">
          <div className="mb-1.5 flex items-center gap-1.5 rounded border border-white/15 bg-[#050810] px-2 py-1">
            <Search className="h-3.5 w-3.5 text-slate-400" />
            <input
              type="text"
              value={heroQuery}
              onChange={(e) => setHeroQuery(e.target.value)}
              placeholder="搜中文名 / 俗称(大嘴/火男) / slug..."
              className="w-full bg-transparent text-xs text-white outline-none placeholder:text-slate-500"
              autoFocus
            />
          </div>
          <div className="mb-1.5 flex flex-wrap gap-1">
            {HERO_ROLE_PILLS.map((pill) => (
              <button
                key={pill.id}
                type="button"
                onClick={() => setHeroRolePill(pill.id)}
                className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold transition ${
                  heroRolePill === pill.id
                    ? 'border-[#0AC8B9] bg-[#0AC8B9]/20 text-[#8FF6ED]'
                    : 'border-white/10 bg-white/5 text-slate-300 hover:border-white/25'
                }`}
              >
                {pill.label}
              </button>
            ))}
          </div>
          <div className="grid max-h-56 grid-cols-2 gap-1 overflow-y-auto pr-1">
            {filteredHeroes.map((h) => (
              <button
                key={h.id}
                type="button"
                onClick={() => {
                  onSelectHero(h.id);
                  setHeroPickerOpen(false);
                  setHeroQuery('');
                }}
                className={`flex items-center gap-2 rounded border px-2 py-1 text-left text-xs transition ${
                  h.id === state.heroId
                    ? 'border-[#0AC8B9] bg-[#0AC8B9]/20 text-white'
                    : 'border-white/5 bg-white/5 text-slate-200 hover:border-white/20'
                }`}
              >
                <GameAvatar src={h.iconUrl} name={h.name} size="xs" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1">
                    <span className="truncate font-semibold">{h.name}</span>
                    {(h.tier === 1 || h.tier === 2) && (
                      <span
                        className={`shrink-0 rounded px-1 py-0 text-[9px] font-bold ${
                          h.tier === 1
                            ? 'bg-amber-500/20 text-amber-300'
                            : 'bg-sky-500/20 text-sky-300'
                        }`}
                      >
                        T{h.tier}
                      </span>
                    )}
                  </div>
                  <div className="truncate text-[10px] text-slate-400">{h.slug}</div>
                </div>
              </button>
            ))}
          </div>
        </div>
      )}

      {!collapsed && (
        <div className="flex flex-col gap-3 p-3 text-xs">
          {/* Stage & Owned Augments */}
          <section className="rounded-lg border border-white/10 bg-[#0E1524]/85 p-2.5">
            <div className="mb-2 flex items-center justify-between">
              <div className="flex items-center gap-1">
                {Array.from({ length: stageMax }, (_, i) => i + 1).map((s) => (
                  <span
                    key={s}
                    className={`rounded px-1.5 py-0.5 font-mono text-[10px] font-bold tabular-nums ${
                      s === state.stage
                        ? 'bg-[#0AC8B9] text-[#05101C]'
                        : s < state.stage
                          ? 'bg-[#C8AA6E]/30 text-[#F0E6D2]'
                          : 'bg-white/5 text-slate-500'
                    }`}
                  >
                    S{s}
                  </span>
                ))}
              </div>
              <button
                type="button"
                onClick={() => setAugPickerOpen((v) => !v)}
                className="inline-flex items-center gap-1 rounded border border-[#0AC8B9]/40 bg-[#0AC8B9]/10 px-1.5 py-0.5 text-[10px] font-semibold text-[#8FF6ED] hover:bg-[#0AC8B9]/20"
              >
                <Plus className="h-3 w-3" />
                补录
              </button>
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
              <div className="text-[11px] text-slate-400">尚未锁定海克斯，选牌或点击右上角「补录」</div>
            )}

            {augPickerOpen && (
              <div className="mt-2 rounded-md border border-[#0AC8B9]/40 bg-[#060A12] p-2">
                <input
                  type="text"
                  value={augQuery}
                  onChange={(e) => setAugQuery(e.target.value)}
                  placeholder="搜索海克斯名称补录..."
                  className="mb-1.5 w-full rounded border border-white/10 bg-[#0E1524] px-2 py-1 text-[11px] text-white outline-none"
                />
                <div className="mb-1.5 flex flex-wrap gap-1">
                  {AUG_RARITY_PILLS.map((pill) => (
                    <button
                      key={pill.id}
                      type="button"
                      onClick={() => setAugRarityPill(pill.id)}
                      className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold transition ${
                        augRarityPill === pill.id
                          ? 'border-[#0AC8B9] bg-[#0AC8B9]/20 text-[#8FF6ED]'
                          : 'border-white/10 bg-white/5 text-slate-300 hover:border-white/25'
                      }`}
                    >
                      {pill.label}
                    </button>
                  ))}
                </div>
                <div className="flex max-h-52 flex-wrap gap-1 overflow-y-auto pr-0.5">
                  {filteredAugments.map((a) => (
                    <button
                      key={a.id}
                      type="button"
                      onClick={() => {
                        onLockAugment(a.id);
                        setAugPickerOpen(false);
                        setAugQuery('');
                      }}
                      className="rounded border border-white/10 bg-white/5 px-2 py-0.5 text-[10px] text-slate-200 hover:border-[#0AC8B9] hover:text-white"
                    >
                      + {a.name}
                    </button>
                  ))}
                </div>
              </div>
            )}
          </section>

          {/* Track Switcher */}
          <section>
            <div className="mb-1.5 flex items-center justify-between text-[11px] text-slate-400">
              <span className="inline-flex items-center gap-1 font-semibold text-[#F0E6D2]">
                <Sparkles className="h-3.5 w-3.5 text-[#C8AA6E]" />
                流派轨道 (Ctrl+Alt+X 轮换)
              </span>
              <span className="font-mono text-[10px] text-[#0AC8B9]">
                {plan.coreBuildSource === 'track_blended' ? '轨道融合' : '常规高胜'}
              </span>
            </div>
            <div className="flex flex-wrap gap-1.5">
              <button
                type="button"
                onClick={() => onSelectTrack(null)}
                className={`rounded-md border px-2 py-1 text-[11px] font-medium transition ${
                  state.selectedTrackId === null
                    ? 'border-[#C8AA6E] bg-[#C8AA6E]/20 text-[#F0E6D2]'
                    : 'border-white/10 bg-white/5 text-slate-300 hover:border-white/25'
                }`}
              >
                常规高胜
              </button>
              {plan.recommendedTracks.slice(0, 3).map((t) => {
                const active =
                  state.selectedTrackId === t.id ||
                  (state.selectedTrackId === null && plan.activeTrack?.id === t.id);
                return (
                  <button
                    key={t.id}
                    type="button"
                    onClick={() => onSelectTrack(t.id)}
                    className={`rounded-md border px-2 py-1 text-[11px] font-medium transition ${
                      active
                        ? 'border-[#0AC8B9] bg-[#0AC8B9]/20 text-[#8FF6ED]'
                        : 'border-white/10 bg-white/5 text-slate-300 hover:border-white/25'
                    }`}
                  >
                    {t.name}{' '}
                    <span className="font-mono text-[10px] tabular-nums opacity-80">
                      {t.affinityScore.toFixed(0)}
                    </span>
                  </button>
                );
              })}
            </div>
          </section>

          {/* Core Build & Skill Order */}
          <section className="rounded-lg border border-white/10 bg-[#0E1524]/85 p-2.5">
            <div className="mb-2 flex items-center justify-between">
              <span className="inline-flex items-center gap-1 font-semibold text-[#F0E6D2]">
                <Swords className="h-3.5 w-3.5 text-[#C8AA6E]" />
                核心三件套
              </span>
              <span className="rounded bg-white/5 px-1.5 py-0.5 font-mono text-[10px] text-[#0AC8B9]">
                加点 {plan.skillOrder}
              </span>
            </div>

            <div className="grid grid-cols-3 gap-1.5">
              {plan.coreItems.map((item) => (
                <div
                  key={item.id}
                  className="flex flex-col items-center gap-1 rounded-md border border-white/10 bg-[#070B14] p-1.5 text-center"
                >
                  <GameAvatar src={item.iconUrl} name={item.name} size="sm" />
                  <span className="line-clamp-1 text-[10px] font-medium text-slate-200">{item.name}</span>
                  <span className="font-mono text-[9px] tabular-nums text-amber-300">{item.gold}G</span>
                </div>
              ))}
            </div>

            {plan.flexItems.length > 0 && (
              <div className="mt-2 flex items-center gap-1.5 border-t border-white/10 pt-2">
                <span className="shrink-0 text-[10px] text-slate-400">备选</span>
                <div className="flex flex-wrap gap-1.5">
                  {plan.flexItems.map((item) => (
                    <div
                      key={item.id}
                      className="inline-flex items-center gap-1 rounded border border-white/10 bg-white/5 px-1.5 py-0.5 text-[10px] text-slate-200"
                    >
                      <GameAvatar src={item.iconUrl} name={item.name} size="xs" />
                      <span>{item.name}</span>
                    </div>
                  ))}
                </div>
              </div>
            )}

            <p className="mt-2 text-[11px] leading-snug text-slate-400">{plan.skillPriorityNote}</p>
          </section>

          {/* Counter Alerts */}
          {plan.counterAlerts.length > 0 && (
            <section className="flex flex-col gap-1.5">
              {plan.counterAlerts.map((alert) => (
                <div
                  key={alert.id}
                  className="rounded-lg border border-rose-500/50 bg-rose-950/35 p-2.5"
                >
                  <div className="mb-1 flex items-center gap-1.5 text-[11px] font-bold text-rose-200">
                    <AlertTriangle className="h-3.5 w-3.5 text-rose-400" />
                    {alert.badge}
                  </div>
                  <p className="mb-1.5 text-[11px] leading-snug text-rose-100/85">{alert.reason}</p>
                  <div className="flex flex-wrap gap-1.5">
                    {alert.recommendedItems.map((item) => (
                      <span
                        key={item.id}
                        className="inline-flex items-center gap-1 rounded border border-rose-400/40 bg-rose-500/15 px-1.5 py-0.5 text-[10px] text-rose-100"
                      >
                        <GameAvatar src={item.iconUrl} name={item.name} size="xs" />
                        {item.name}
                      </span>
                    ))}
                  </div>
                </div>
              ))}
            </section>
          )}

          {/* Fountain Shopping Assistant */}
          <section
            className={`rounded-lg border p-2.5 ${
              state.board.isDead
                ? 'hex-pulse-amber border-amber-400/75 bg-amber-950/30'
                : 'border-white/10 bg-[#0E1524]/85'
            }`}
          >
            <div className="mb-1.5 flex items-center justify-between">
              <span className="inline-flex items-center gap-1 font-semibold text-amber-200">
                <ShoppingBag className="h-3.5 w-3.5" />
                {state.board.isDead
                  ? (state.board.respawnTimer ?? 0) > 0
                    ? `阵亡补装窗 · ${(state.board.respawnTimer ?? 0).toFixed(0)}s 后复活`
                    : '灰屏泉水购物助手'
                  : '下一波出装规划'}
              </span>
              <span className="inline-flex items-center gap-1 font-mono text-[11px] font-bold tabular-nums text-amber-300">
                <Coins className="h-3 w-3" />
                {state.board.currentGold}G
              </span>
            </div>

            {plan.shoppingPlan.immediateBuys.length > 0 && (
              <div className="mb-1.5 flex flex-wrap gap-1.5">
                {plan.shoppingPlan.immediateBuys.map((item) => (
                  <div
                    key={item.id}
                    className="inline-flex items-center gap-1.5 rounded-md border border-amber-400/40 bg-amber-500/15 px-2 py-1 text-[11px] font-semibold text-amber-100"
                  >
                    <GameAvatar src={item.iconUrl} name={item.name} size="xs" />
                    <span>{item.name}</span>
                    <span className="font-mono text-[10px] tabular-nums text-amber-300">{item.gold}G</span>
                  </div>
                ))}
              </div>
            )}

            <div className="flex flex-wrap gap-2 text-[10px] tabular-nums text-slate-300">
              {plan.shoppingPlan.deductedGold > 0 && (
                <span className="rounded bg-emerald-500/15 px-1.5 py-0.5 text-emerald-300">
                  散件抵扣 -{plan.shoppingPlan.deductedGold}G
                </span>
              )}
              {!plan.shoppingPlan.canCompleteNow && plan.shoppingPlan.remainingGoldToFinish > 0 && (
                <span className="rounded bg-white/10 px-1.5 py-0.5 text-slate-200">
                  距成装还差 {plan.shoppingPlan.remainingGoldToFinish}G
                </span>
              )}
            </div>

            <p className="mt-1.5 text-[11px] leading-snug text-slate-300">{plan.shoppingPlan.rationale}</p>
          </section>

          {ui.coachTip && (
            <div className="rounded-md border border-[#0AC8B9]/30 bg-[#0AC8B9]/10 px-2.5 py-1.5 text-[11px] text-[#B6F7F1]">
              {ui.coachTip}
            </div>
          )}
        </div>
      )}
    </aside>
  );
}
