import {
  Check,
  Clock,
  Coins,
  Footprints,
  Gem,
  Plus,
  Radar,
  RefreshCw,
  RotateCcw,
  Search,
  Settings,
  Sparkles,
  Swords,
  Type,
  X,
} from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { filterAugments, filterHeroes } from '../bridge/catalogHelpers';
import { UI_SCALE_OPTIONS, type UiScale } from '../hooks/useUiScale';
import type {
  AugmentRarity,
  CatalogSnapshot,
  RoiDiagnosticResult,
  SessionCommand,
  SessionProjection,
} from '../types/session';
import { formatRatePct, formatSignedRatePct } from '../utils/format';
import { GameAvatar } from './GameIcons';
import { ItemIcon } from './ItemIcon';

interface ConsoleWorkspaceProps {
  projection: SessionProjection;
  catalog: CatalogSnapshot;
  onDispatch: (command: SessionCommand) => void;
  uiScale?: UiScale;
  onSetUiScale?: (scale: UiScale) => void;
  onCycleUiScale?: () => void;
  onExportRoiDiagnostic?: () => Promise<RoiDiagnosticResult>;
}

export interface ConsoleKeyDownContext {
  activeElement: HTMLElement | null;
  offeredAugments: string[];
  onClearQueries: () => void;
  onFocusHeroSearch: () => void;
  onLockAugment: (augmentId: string) => void;
  onDealRandom: (count: 3 | 4) => void;
}

export function handleConsoleKeyDown(
  e: Pick<
    KeyboardEvent,
    'isComposing' | 'keyCode' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'key' | 'preventDefault'
  >,
  ctx: ConsoleKeyDownContext,
): boolean {
  if (e.isComposing || e.keyCode === 229) return false;
  if (e.metaKey || e.ctrlKey || e.altKey) return false;
  const active = ctx.activeElement;
  const tag = active?.tagName;
  const isInput =
    tag === 'INPUT' ||
    tag === 'TEXTAREA' ||
    tag === 'SELECT' ||
    Boolean((active as HTMLElement | null)?.isContentEditable);

  if (e.key === 'Escape') {
    if (isInput && active) {
      active.blur?.();
    }
    ctx.onClearQueries();
    return true;
  }

  if (isInput) return false;

  if (e.key === '/') {
    e.preventDefault();
    ctx.onFocusHeroSearch();
    return true;
  }
  if (e.key >= '1' && e.key <= '4') {
    const idx = Number(e.key) - 1;
    const offeredId = ctx.offeredAugments[idx];
    if (offeredId) {
      e.preventDefault();
      ctx.onLockAugment(offeredId);
      return true;
    }
    return false;
  }
  if (e.key === 'r' || e.key === 'R') {
    e.preventDefault();
    ctx.onDealRandom(e.shiftKey ? 4 : 3);
    return true;
  }
  return false;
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

function AugmentIcon({
  src,
  name,
  rarity,
}: {
  src?: string;
  name: string;
  rarity: AugmentRarity;
}) {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
  }, [src]);

  if (!src || failed) {
    return (
      <span
        className={`inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border ${augRarityRing(rarity)}`}
        aria-hidden="true"
      >
        <Gem className="h-3.5 w-3.5" />
      </span>
    );
  }

  return (
    <img
      src={src}
      alt={name}
      loading="lazy"
      onError={() => setFailed(true)}
      className={`h-7 w-7 shrink-0 rounded-lg border object-cover ${augRarityRing(rarity)}`}
    />
  );
}

export function ConsoleWorkspace({
  projection,
  catalog,
  onDispatch,
  uiScale = '115',
  onSetUiScale,
}: ConsoleWorkspaceProps) {
  const [heroQuery, setHeroQuery] = useState('');
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [augPickerOpen, setAugPickerOpen] = useState(false);
  const [augQuery, setAugQuery] = useState('');
  const heroSearchRef = useRef<HTMLInputElement | null>(null);

  const { state, plan, sensors, champSelect } = projection;

  const ownedAugmentIds = useMemo(
    () => new Set(state.ownedAugments.map((a) => a.id)),
    [state.ownedAugments],
  );

  const filteredHeroes = useMemo(
    () => filterHeroes(catalog.heroes, heroQuery, 12),
    [catalog.heroes, heroQuery],
  );

  const filteredAugments = useMemo(
    () => filterAugments(catalog.augments, ownedAugmentIds, augQuery, 'all', 24),
    [catalog.augments, ownedAugmentIds, augQuery],
  );

  const sortedBenchHeroes = useMemo(() => {
    if (!champSelect?.benchHeroes) return [];
    return [...champSelect.benchHeroes].sort((a, b) => b.winRate - a.winRate);
  }, [champSelect?.benchHeroes]);

  const goldInt = Math.max(0, Math.floor(state.board.currentGold));
  const starterItems = plan.starterBuilds?.[0] ?? [];
  const bootsItems = (plan.recommendedBoots ?? []).slice(0, 2);
  const topTrack = plan.activeTrack ?? plan.recommendedTracks[0] ?? null;
  const targetAugs = (topTrack?.targetAugments ?? []).slice(0, 5);

  const lcuConnected = sensors.lcuStatus === 'ok';
  const lcuLabel = lcuConnected && sensors.lcuDetail ? sensors.lcuDetail : '等待大厅';

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      handleConsoleKeyDown(e, {
        activeElement: document.activeElement as HTMLElement | null,
        offeredAugments: state.offeredAugments,
        onClearQueries: () => {
          setHeroQuery('');
          setAugQuery('');
          setSettingsOpen(false);
        },
        onFocusHeroSearch: () => heroSearchRef.current?.focus(),
        onLockAugment: (augmentId) => onDispatch({ type: 'lock_augment', augmentId }),
        onDealRandom: () => {},
      });
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [state.offeredAugments, onDispatch]);

  return (
    <div className="min-h-screen bg-transparent text-[#F3EFE6]">
      {/* Slim Top Header (52px) */}
      <header className="hx-frosted-shell sticky top-0 z-30 flex h-[52px] items-center justify-between gap-3 border-x-0 border-t-0 px-4">
        {/* Left: Logo + Title + 3 Clean Status Pills */}
        <div className="flex min-w-0 items-center gap-3">
          <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl border border-[#0ED3C5]/45 bg-[#0ED3C5]/15 font-mono text-xs font-black text-[#9DF7F0]">
            HX
          </div>
          <h1 className="shrink-0 text-sm font-extrabold tracking-wide text-[#F3EFE6]">
            HexTactics 海克斯大乱斗参谋
          </h1>

          <div className="hidden items-center gap-1.5 md:flex">
            {/* 1) 选人大厅 */}
            <span
              data-testid="status-pill-lcu"
              className="hx-frosted-pill inline-flex items-center gap-1.5 px-2.5 py-0.5 text-xs font-bold text-slate-100"
            >
              <span
                className={`h-2 w-2 rounded-full ${
                  lcuConnected
                    ? 'bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.85)]'
                    : 'bg-amber-400/85'
                }`}
              />
              <span className="text-slate-300">选人大厅</span>
              <span className={lcuConnected ? 'text-emerald-200' : 'text-amber-200'}>
                {lcuLabel}
              </span>
            </span>

            {/* 2) 局内同步 */}
            <span
              data-testid="status-pill-live"
              className="hx-frosted-pill inline-flex items-center gap-1.5 px-2.5 py-0.5 text-xs font-bold text-slate-100"
            >
              <span
                className={`h-2 w-2 rounded-full ${
                  state.hasLiveMatch
                    ? 'bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.85)]'
                    : 'bg-slate-400/75'
                }`}
              />
              <span className="text-slate-300">局内同步</span>
              <span className={state.hasLiveMatch ? 'text-emerald-200' : 'text-slate-200'}>
                {state.hasLiveMatch ? '已连接' : '对局待机'}
              </span>
            </span>

            {/* 3) 识牌引擎 */}
            <span
              data-testid="status-pill-vision"
              className="hx-frosted-pill inline-flex items-center gap-1.5 px-2.5 py-0.5 text-xs font-bold text-slate-100"
            >
              <span className="h-2 w-2 rounded-full bg-cyan-400 shadow-[0_0_8px_rgba(34,211,238,0.85)]" />
              <span className="text-slate-300">识牌引擎</span>
              <span className="text-cyan-200">自动就绪</span>
            </span>
          </div>
        </div>

        {/* Right: [Top 5% | 全分段] Toggle + [设置] Glass Button */}
        <div className="relative flex shrink-0 items-center gap-2">
          <div className="hx-frosted-pill inline-flex items-center p-0.5 text-[11px] font-bold">
            <button
              type="button"
              onClick={() => onDispatch({ type: 'set_band', band: 'top' })}
              className={`rounded-full px-2.5 py-1 transition ${
                state.band === 'top'
                  ? 'bg-[#0ED3C5]/25 text-[#9DF7F0]'
                  : 'text-slate-300 hover:text-white'
              }`}
            >
              Top 5%
            </button>
            <button
              type="button"
              onClick={() => onDispatch({ type: 'set_band', band: 'all' })}
              className={`rounded-full px-2.5 py-1 transition ${
                state.band === 'all'
                  ? 'bg-white/15 text-white'
                  : 'text-slate-300 hover:text-white'
              }`}
            >
              全分段
            </button>
          </div>

          <button
            type="button"
            onClick={() => setSettingsOpen((v) => !v)}
            className="hx-frosted-pill inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-semibold text-slate-200 transition hover:border-white/30 hover:text-white"
            aria-expanded={settingsOpen}
          >
            <Settings className="h-3.5 w-3.5 text-[#9DF7F0]" />
            设置
          </button>

          {/* Clean Settings Popover */}
          {settingsOpen && (
            <div className="hx-frosted-shell absolute top-11 right-0 z-40 w-60 rounded-2xl p-3 text-xs">
              {onSetUiScale && (
                <div className="mb-3">
                  <div className="mb-1.5 flex items-center gap-1 text-[11px] font-semibold text-slate-300">
                    <Type className="h-3.5 w-3.5 text-[#0ED3C5]" />
                    界面字号
                  </div>
                  <div className="grid grid-cols-3 gap-1">
                    {UI_SCALE_OPTIONS.map((opt) => (
                      <button
                        key={opt.id}
                        type="button"
                        onClick={() => onSetUiScale(opt.id)}
                        className={`rounded-lg border py-1 text-[11px] font-bold transition ${
                          uiScale === opt.id
                            ? 'border-[#0ED3C5]/60 bg-[#0ED3C5]/20 text-[#9DF7F0]'
                            : 'border-white/10 bg-white/[0.05] text-slate-300 hover:text-white'
                        }`}
                      >
                        {opt.label}
                      </button>
                    ))}
                  </div>
                </div>
              )}

              <div className="flex flex-col gap-1.5">
                <button
                  type="button"
                  onClick={() => {
                    onDispatch({ type: 'trigger_rescan' });
                    setSettingsOpen(false);
                  }}
                  className="inline-flex items-center gap-2 rounded-xl border border-[#0ED3C5]/35 bg-[#0ED3C5]/15 px-3 py-1.5 font-semibold text-[#9DF7F0] transition hover:bg-[#0ED3C5]/25"
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                  立即重扫选牌
                </button>
                <button
                  type="button"
                  onClick={() => {
                    onDispatch({ type: 'reset_match' });
                    setSettingsOpen(false);
                  }}
                  className="inline-flex items-center gap-2 rounded-xl border border-rose-400/35 bg-rose-500/15 px-3 py-1.5 font-semibold text-rose-200 transition hover:bg-rose-500/25"
                >
                  <RotateCcw className="h-3.5 w-3.5" />
                  重置对局
                </button>
              </div>
            </div>
          )}
        </div>
      </header>

      {/* Context-Driven Main Body */}
      <main className="mx-auto max-w-6xl p-4">
        {/* ================= MODE A: 选人备战席胜率雷达 ================= */}
        {champSelect?.active ? (
          <section data-testid="console-champ-select-radar" className="flex flex-col gap-4">
            <div className="hx-frosted-shell rounded-2xl p-4">
              <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <Radar className="h-5 w-5 text-[#0ED3C5]" />
                  <h2 className="text-base font-extrabold text-[#F3EFE6]">选人备战席胜率雷达</h2>
                </div>
                <span className="hx-frosted-pill inline-flex items-center gap-1 border-[#0ED3C5]/45 bg-[#0ED3C5]/15 px-3 py-1 font-mono text-xs font-bold tabular-nums text-[#9DF7F0]">
                  <Clock className="h-3.5 w-3.5" />
                  倒计时 {Math.max(0, Math.ceil(champSelect.timeLeftSec))}s
                </span>
              </div>

              {/* Luminous Swap Recommendation Banner */}
              <div
                className={`mb-4 rounded-xl border px-3.5 py-2.5 text-sm font-bold ${
                  champSelect.bestSwapHeroId
                    ? 'border-emerald-400/55 bg-gradient-to-r from-emerald-500/25 via-[#0ED3C5]/15 to-amber-500/15 text-emerald-100'
                    : 'border-white/15 bg-white/[0.06] text-slate-200'
                }`}
              >
                {champSelect.swapAdvice ||
                  (champSelect.bestSwapHeroId
                    ? '推荐秒抢备战席高胜率英雄'
                    : '当前手牌最优 · 稳住主力')}
              </div>

              <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
                {/* Current Hero Card */}
                {champSelect.currentHero && (
                  <div className="hx-frosted-card p-4 lg:col-span-5">
                    <div className="mb-3 flex items-center gap-3">
                      <GameAvatar
                        src={champSelect.currentHero.iconUrl}
                        name={champSelect.currentHero.name}
                        size="md"
                      />
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2">
                          <span className="truncate text-base font-extrabold text-white">
                            {champSelect.currentHero.name}
                          </span>
                          <span className="rounded-md bg-amber-500/25 px-1.5 py-0.5 font-mono text-[11px] font-bold text-amber-200">
                            T{champSelect.currentHero.tier}
                          </span>
                        </div>
                        <div className="mt-0.5 font-mono text-xs text-[#9DF7F0]">
                          Mayhem 胜率 {formatRatePct(champSelect.currentHero.winRate)}
                        </div>
                      </div>
                    </div>

                    {topTrack && (
                      <div className="mb-3 rounded-xl border border-[#0ED3C5]/30 bg-[#0ED3C5]/10 px-3 py-2 text-xs">
                        <div className="font-bold text-[#9DF7F0]">#1 推荐流派：{topTrack.name}</div>
                        <div className="mt-0.5 text-slate-300">{topTrack.liveReason}</div>
                      </div>
                    )}

                    {(starterItems.length > 0 || bootsItems.length > 0) && (
                      <div className="flex flex-wrap gap-1.5">
                        {starterItems.map((item) => (
                          <span
                            key={item.id}
                            className="inline-flex items-center gap-1 rounded-lg border border-white/15 bg-white/[0.06] px-2 py-1 text-xs"
                          >
                            <ItemIcon
                              itemId={item.id}
                              name={item.name}
                              iconUrl={item.iconUrl}
                              className="h-4 w-4 rounded"
                            />
                            <span>{item.name}</span>
                          </span>
                        ))}
                        {bootsItems.slice(0, 1).map((boot) => (
                          <span
                            key={boot.id}
                            className="inline-flex items-center gap-1 rounded-lg border border-[#F0D598]/35 bg-[#F0D598]/15 px-2 py-1 text-xs text-[#F0D598]"
                          >
                            <ItemIcon
                              itemId={boot.id}
                              name={boot.name}
                              iconUrl={boot.iconUrl}
                              className="h-4 w-4 rounded"
                            />
                            <span>{boot.name}</span>
                          </span>
                        ))}
                      </div>
                    )}
                  </div>
                )}

                {/* Bench Heroes Sorted Grid */}
                <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:col-span-7">
                  {sortedBenchHeroes.map((hero) => {
                    const isBest = champSelect.bestSwapHeroId === hero.heroId;
                    return (
                      <button
                        key={hero.heroId}
                        type="button"
                        onClick={() => onDispatch({ type: 'select_hero', heroId: hero.heroId })}
                        className={`hx-frosted-card flex items-center justify-between gap-3 p-3 text-left ${
                          isBest ? 'border-emerald-400/65 bg-emerald-500/15' : ''
                        }`}
                      >
                        <div className="flex min-w-0 items-center gap-2.5">
                          <GameAvatar src={hero.iconUrl} name={hero.name} size="sm" />
                          <div className="min-w-0">
                            <div className="flex items-center gap-1.5">
                              <span className="truncate text-sm font-bold text-white">
                                {hero.name}
                              </span>
                              <span className="rounded bg-white/10 px-1 py-0 font-mono text-[10px] font-bold text-amber-200">
                                T{hero.tier}
                              </span>
                            </div>
                            <div className="text-[11px] text-slate-300">{hero.title}</div>
                          </div>
                        </div>
                        <div className="shrink-0 text-right font-mono tabular-nums">
                          <div className="text-sm font-extrabold text-white">
                            {formatRatePct(hero.winRate)}
                          </div>
                          <div
                            className={`text-xs font-bold ${
                              hero.deltaVsCurrent >= 0 ? 'text-emerald-300' : 'text-rose-300'
                            }`}
                          >
                            {formatSignedRatePct(hero.deltaVsCurrent)}
                          </div>
                        </div>
                      </button>
                    );
                  })}
                </div>
              </div>
            </div>
          </section>
        ) : state.hasLiveMatch ? (
          /* ================= MODE B: 局内实时总览 ================= */
          <section
            data-testid="console-live-dashboard"
            className="grid grid-cols-1 gap-4 lg:grid-cols-12"
          >
            {/* Left Card: Current Hero + Live Build */}
            <div className="hx-frosted-shell flex flex-col gap-4 rounded-2xl p-4 lg:col-span-7">
              <div className="flex items-center justify-between gap-3">
                <div className="flex items-center gap-3">
                  <GameAvatar src={plan.heroIconUrl} name={plan.heroName} size="md" />
                  <div>
                    <div className="flex items-center gap-2">
                      <h2 className="text-lg font-extrabold text-white">{plan.heroName}</h2>
                      {plan.buildPhaseLabel && (
                        <span className="hx-frosted-pill border-[#0ED3C5]/40 bg-[#0ED3C5]/15 px-2.5 py-0.5 text-xs font-bold text-[#9DF7F0]">
                          {plan.buildPhaseLabel}
                        </span>
                      )}
                    </div>
                    <div className="mt-0.5 text-xs text-slate-300">
                      胜率 {formatRatePct(plan.heroBaseWinRate)} · 加点 {plan.skillOrder}
                    </div>
                  </div>
                </div>
                <div className="hx-frosted-pill inline-flex items-center gap-1.5 border-amber-400/40 bg-amber-500/15 px-3 py-1 font-mono text-sm font-extrabold text-[#F0D598]">
                  <Coins className="h-4 w-4" />
                  {goldInt}G
                </div>
              </div>

              {/* Core 3 Items */}
              <div>
                <div className="mb-2 flex items-center justify-between text-xs font-bold text-slate-200">
                  <span className="inline-flex items-center gap-1.5">
                    <Swords className="h-3.5 w-3.5 text-[#F0D598]" />
                    核心三件套
                  </span>
                  <span className="font-mono text-[#F0D598]">
                    {plan.shoppingPlan.remainingGoldToFinish === 0
                      ? '金币已够直出成装'
                      : `距下件还差 ${plan.shoppingPlan.remainingGoldToFinish}G`}
                  </span>
                </div>
                <div className="grid grid-cols-3 gap-2.5">
                  {plan.coreItems.slice(0, 3).map((item, idx) => (
                    <div
                      key={item.id}
                      className="hx-frosted-card flex flex-col items-center gap-1.5 p-3 text-center"
                    >
                      <span className="text-xs font-extrabold text-slate-200">核心 #{idx + 1}</span>
                      <ItemIcon
                        itemId={item.id}
                        name={item.name}
                        iconUrl={item.iconUrl}
                        className="h-11 w-11 rounded-xl border-2 border-amber-300/75 shadow"
                      />
                      <span className="line-clamp-1 text-[13px] font-extrabold text-white">
                        {item.name}
                      </span>
                      <span className="font-mono text-xs font-extrabold text-amber-300">
                        {item.gold}G
                      </span>
                    </div>
                  ))}
                </div>
              </div>

              {/* Starter & Boots + Flex Items */}
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                {(starterItems.length > 0 || bootsItems.length > 0) && (
                  <div className="hx-frosted-card p-3">
                    <div className="mb-1.5 inline-flex items-center gap-1 text-xs font-bold text-[#9DF7F0]">
                      <Footprints className="h-3.5 w-3.5" />
                      出门装 & 本命鞋
                    </div>
                    <div className="flex flex-wrap gap-1.5">
                      {[...starterItems, ...bootsItems.slice(0, 1)].map((item) => (
                        <span
                          key={item.id}
                          className="inline-flex items-center gap-1 rounded-lg border border-white/12 bg-white/[0.05] px-2 py-1 text-xs"
                        >
                          <ItemIcon
                            itemId={item.id}
                            name={item.name}
                            iconUrl={item.iconUrl}
                            className="h-4 w-4 rounded"
                          />
                          <span>{item.name}</span>
                        </span>
                      ))}
                    </div>
                  </div>
                )}

                {plan.flexItems.length > 0 && (
                  <div className="hx-frosted-card p-3">
                    <div className="mb-1.5 text-xs font-bold text-slate-200">备选变阵装</div>
                    <div className="flex flex-wrap gap-1.5">
                      {plan.flexItems.slice(0, 4).map((item) => (
                        <span
                          key={item.id}
                          className="inline-flex items-center gap-1 rounded-lg border border-white/12 bg-white/[0.05] px-2 py-1 text-xs"
                        >
                          <ItemIcon
                            itemId={item.id}
                            name={item.name}
                            iconUrl={item.iconUrl}
                            className="h-4 w-4 rounded"
                          />
                          <span>{item.name}</span>
                        </span>
                      ))}
                    </div>
                  </div>
                )}
              </div>
            </div>

            {/* Right Card: Active Track + S1-S4 Owned Augments */}
            <div className="hx-frosted-shell flex flex-col gap-4 rounded-2xl p-4 lg:col-span-5">
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-1.5 text-sm font-extrabold text-[#9DF7F0]">
                  <Sparkles className="h-4 w-4 text-[#0ED3C5]" />
                  {topTrack ? topTrack.name : '智能最优流派'}
                </div>
                <button
                  type="button"
                  onClick={() => setAugPickerOpen((v) => !v)}
                  className="hx-frosted-pill inline-flex items-center gap-1 border-[#0ED3C5]/45 bg-[#0ED3C5]/15 px-2.5 py-1 text-xs font-bold text-[#9DF7F0] transition hover:bg-[#0ED3C5]/25"
                >
                  <Plus className="h-3.5 w-3.5" />
                  补录海克斯
                </button>
              </div>

              {augPickerOpen && (
                <div className="hx-frosted-card p-2.5">
                  <input
                    type="text"
                    value={augQuery}
                    onChange={(e) => setAugQuery(e.target.value)}
                    placeholder="输入中文名如 高压锅 / 虚幻武器..."
                    className="mb-2 w-full rounded-lg border border-white/15 bg-black/30 px-2.5 py-1.5 text-xs text-white outline-none placeholder:text-slate-400"
                    autoFocus
                  />
                  <div className="flex max-h-32 flex-wrap gap-1.5 overflow-y-auto">
                    {filteredAugments.map((a) => (
                      <button
                        key={a.id}
                        type="button"
                        onClick={() => {
                          onDispatch({ type: 'lock_augment', augmentId: a.id });
                          setAugPickerOpen(false);
                          setAugQuery('');
                        }}
                        className="rounded-lg border border-white/15 bg-white/[0.06] px-2 py-1 text-xs font-semibold text-slate-100 hover:border-[#0ED3C5]/60"
                      >
                        + {a.name}
                      </button>
                    ))}
                  </div>
                </div>
              )}

              <div className="flex flex-col gap-2">
                <div className="text-xs font-bold text-slate-300">
                  已持有海克斯 (S1-S{Math.max(6, state.stage)} · {state.ownedAugments.length})
                </div>
                {state.ownedAugments.length > 0 ? (
                  state.ownedAugments.map((aug) => (
                    <div
                      key={aug.id}
                      className="hx-frosted-card flex items-start justify-between gap-2.5 p-2.5"
                    >
                      <div className="flex min-w-0 items-start gap-2.5">
                        <AugmentIcon src={aug.iconUrl} name={aug.name} rarity={aug.rarity} />
                        <div className="min-w-0">
                          <div className="text-xs font-bold text-white">{aug.name}</div>
                          {aug.desc && (
                            <p className="mt-0.5 text-[11px] leading-snug text-slate-300">
                              {aug.desc}
                            </p>
                          )}
                        </div>
                      </div>
                      <button
                        type="button"
                        onClick={() => onDispatch({ type: 'remove_augment', augmentId: aug.id })}
                        aria-label={`移除 ${aug.name}`}
                        className="shrink-0 rounded-md p-1 text-slate-400 hover:bg-rose-500/20 hover:text-rose-200"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  ))
                ) : (
                  <div className="hx-frosted-card p-3 text-xs text-slate-300">
                    尚未锁定海克斯，选牌识别后将自动同步，或点右上角「+ 补录海克斯」手动添加。
                  </div>
                )}
              </div>
            </div>
          </section>
        ) : (
          /* ================= MODE C: 清爽备战速查态 ================= */
          <section data-testid="console-idle-lookup" className="flex flex-col gap-4">
            {/* Airy Frosted Hero Search Bar + Quick Hero Avatar Pills */}
            <div className="hx-frosted-shell rounded-2xl p-4">
              <div className="mb-3 flex items-center gap-2.5 rounded-xl border border-white/15 bg-black/25 px-3.5 py-2.5">
                <Search className="h-4 w-4 shrink-0 text-[#9DF7F0]" />
                <input
                  ref={heroSearchRef}
                  type="text"
                  aria-label="搜索英雄"
                  value={heroQuery}
                  onChange={(e) => setHeroQuery(e.target.value)}
                  placeholder="输入英雄名/称号，提前速览海克斯大乱斗 T1 流派与出装..."
                  className="w-full bg-transparent text-sm text-white outline-none placeholder:text-slate-400"
                />
                {heroQuery && (
                  <button
                    type="button"
                    aria-label="清空英雄搜索"
                    onClick={() => setHeroQuery('')}
                    className="rounded-md p-1 text-slate-400 hover:bg-white/10 hover:text-white"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                )}
              </div>

              <div className="flex flex-wrap gap-2">
                {filteredHeroes.map((h) => {
                  const selected = h.id === state.heroId;
                  return (
                    <button
                      key={h.id}
                      type="button"
                      onClick={() => onDispatch({ type: 'select_hero', heroId: h.id })}
                      className={`hx-frosted-pill inline-flex items-center gap-1.5 py-1 pr-3 pl-1.5 text-xs font-semibold transition ${
                        selected
                          ? 'border-[#0ED3C5]/65 bg-[#0ED3C5]/20 text-white'
                          : 'text-slate-200 hover:border-white/30 hover:bg-white/12'
                      }`}
                    >
                      <GameAvatar src={h.iconUrl} name={h.name} size="xs" rounded="full" />
                      <span>{h.name}</span>
                      <span className="font-mono text-[10px] text-[#9DF7F0]">
                        {formatRatePct(h.winRate)}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Clean 2-Column Frosted Showcase */}
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
              {/* Left: #1 Track, Starter & Boots, Core 3 + Flex */}
              <div className="hx-frosted-shell flex flex-col gap-4 rounded-2xl p-4 lg:col-span-7">
                <div className="flex items-center justify-between gap-3">
                  <div className="flex items-center gap-3">
                    <GameAvatar src={plan.heroIconUrl} name={plan.heroName} size="md" />
                    <div>
                      <div className="flex items-center gap-2">
                        <h2 className="text-lg font-extrabold text-white">{plan.heroName}</h2>
                        {topTrack && (
                          <span className="hx-frosted-pill border-[#0ED3C5]/40 bg-[#0ED3C5]/15 px-2.5 py-0.5 text-xs font-bold text-[#9DF7F0]">
                            #1 {topTrack.name}
                          </span>
                        )}
                      </div>
                      <p className="mt-0.5 text-xs text-slate-300">
                        Mayhem 胜率 {formatRatePct(plan.heroBaseWinRate)} · 加点 {plan.skillOrder}
                      </p>
                    </div>
                  </div>
                </div>

                {/* Core 3 Items */}
                <div className="grid grid-cols-3 gap-2.5">
                  {plan.coreItems.slice(0, 3).map((item, idx) => (
                    <div
                      key={item.id}
                      className="hx-frosted-card flex flex-col items-center gap-1.5 p-3 text-center"
                    >
                      <span className="text-xs font-extrabold text-slate-200">核心 #{idx + 1}</span>
                      <ItemIcon
                        itemId={item.id}
                        name={item.name}
                        iconUrl={item.iconUrl}
                        className="h-11 w-11 rounded-xl border-2 border-amber-300/75 shadow"
                      />
                      <span className="line-clamp-1 text-[13px] font-extrabold text-white">
                        {item.name}
                      </span>
                      <span className="font-mono text-xs font-extrabold text-amber-300">
                        {item.gold}G
                      </span>
                    </div>
                  ))}
                </div>

                {/* Starter & Boots + Flex */}
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  {(starterItems.length > 0 || bootsItems.length > 0) && (
                    <div className="hx-frosted-card p-3">
                      <div className="mb-1.5 inline-flex items-center gap-1 text-xs font-bold text-[#9DF7F0]">
                        <Footprints className="h-3.5 w-3.5" />
                        出门装 & 本命鞋
                      </div>
                      <div className="flex flex-wrap gap-1.5">
                        {[...starterItems, ...bootsItems.slice(0, 1)].map((item) => (
                          <span
                            key={item.id}
                            className="inline-flex items-center gap-1 rounded-lg border border-white/12 bg-white/[0.05] px-2 py-1 text-xs"
                          >
                            <ItemIcon
                              itemId={item.id}
                              name={item.name}
                              iconUrl={item.iconUrl}
                              className="h-4 w-4 rounded"
                            />
                            <span>{item.name}</span>
                          </span>
                        ))}
                      </div>
                    </div>
                  )}

                  {plan.flexItems.length > 0 && (
                    <div className="hx-frosted-card p-3">
                      <div className="mb-1.5 text-xs font-bold text-slate-200">备选变阵装</div>
                      <div className="flex flex-wrap gap-1.5">
                        {plan.flexItems.slice(0, 4).map((item) => (
                          <span
                            key={item.id}
                            className="inline-flex items-center gap-1 rounded-lg border border-white/12 bg-white/[0.05] px-2 py-1 text-xs"
                          >
                            <ItemIcon
                              itemId={item.id}
                              name={item.name}
                              iconUrl={item.iconUrl}
                              className="h-4 w-4 rounded"
                            />
                            <span>{item.name}</span>
                          </span>
                        ))}
                      </div>
                    </div>
                  )}
                </div>
              </div>

              {/* Right: Top 5 Target Augments */}
              <div className="hx-frosted-shell flex flex-col gap-3 rounded-2xl p-4 lg:col-span-5">
                <div className="flex items-center gap-1.5 text-sm font-extrabold text-[#9DF7F0]">
                  <Sparkles className="h-4 w-4 text-[#0ED3C5]" />
                  Top 5 目标海克斯
                </div>
                <div className="flex flex-col gap-2">
                  {targetAugs.map((aug) => (
                    <div key={aug.id} className="hx-frosted-card flex items-start gap-2.5 p-2.5">
                      <AugmentIcon src={aug.iconUrl} name={aug.name} rarity={aug.rarity} />
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-1.5">
                          <span className="truncate text-xs font-bold text-white">{aug.name}</span>
                          {ownedAugmentIds.has(aug.id) && (
                            <Check className="h-3.5 w-3.5 text-emerald-300" />
                          )}
                        </div>
                        {aug.desc && (
                          <p className="mt-0.5 line-clamp-2 text-[11px] leading-snug text-slate-300">
                            {aug.desc}
                          </p>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          </section>
        )}
      </main>
    </div>
  );
}
