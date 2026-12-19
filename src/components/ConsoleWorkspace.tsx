import {
  Activity,
  Camera,
  Clock,
  Eye,
  FlaskConical,
  Footprints,
  Gem,
  Layers,
  LayoutDashboard,
  Lock,
  Plus,
  Radio,
  RefreshCw,
  RotateCcw,
  ScanSearch,
  Search,
  Sparkles,
  Type,
  Unlock,
  Users,
  Wand2,
  X,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  filterAugments,
  filterHeroes,
  pickRandomOffer,
  type RarityFilter,
} from '../bridge/catalogHelpers';
import { UI_SCALE_OPTIONS, type UiScale } from '../hooks/useUiScale';
import type {
  CatalogSnapshot,
  RoiDiagnosticResult,
  SessionCommand,
  SessionProjection,
} from '../types/session';
import { BattlegroundsWorkbench } from './BattlegroundsWorkbench';
import { formatRatePct } from '../utils/format';
import { CardsHud } from './CardsHud';
import { AugmentBadge, GameAvatar } from './GameIcons';
import { OverlayInspector } from './OverlayInspector';
import { TacticsDrawer } from './TacticsDrawer';

interface ConsoleWorkspaceProps {
  projection: SessionProjection;
  catalog: CatalogSnapshot;
  onDispatch: (command: SessionCommand) => void;
  uiScale?: UiScale;
  onSetUiScale?: (scale: UiScale) => void;
  onCycleUiScale?: () => void;
  onExportRoiDiagnostic?: () => Promise<RoiDiagnosticResult>;
}

type WorkspaceTab = 'live' | 'lab' | 'inspector';

function sensorBadgeStyle(status: string): { dot: string; text: string; label: string } {
  const s = status.toLowerCase();
  if (s === 'connected' || s === 'active' || s === 'ok' || s === 'ready') {
    return { dot: 'bg-emerald-400', text: 'text-emerald-300', label: '已连接' };
  }
  if (s === 'idle' || s === 'standby' || s === 'waiting' || s === 'degraded') {
    return { dot: 'bg-amber-400', text: 'text-amber-300', label: '待机监听' };
  }
  return { dot: 'bg-rose-400', text: 'text-rose-300', label: '未连接' };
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
  e: Pick<KeyboardEvent, 'isComposing' | 'keyCode' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'key' | 'preventDefault'>,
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

export function ConsoleWorkspace({
  projection,
  catalog,
  onDispatch,
  uiScale = '115',
  onSetUiScale,
  onCycleUiScale,
  onExportRoiDiagnostic,
}: ConsoleWorkspaceProps) {
  const [activeTab, setActiveTab] = useState<WorkspaceTab>('live');
  const [heroQuery, setHeroQuery] = useState('');
  const [augQuery, setAugQuery] = useState('');
  const [augRarity, setAugRarity] = useState<RarityFilter>('all');
  const [draftOfferIds, setDraftOfferIds] = useState<string[]>([]);
  const [roiNotice, setRoiNotice] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null);
  const heroSearchRef = useRef<HTMLInputElement | null>(null);

  const { state, plan, ui, sensors } = projection;

  const liveBadge = sensorBadgeStyle(sensors.liveClientStatus);
  const visionBadge = sensorBadgeStyle(sensors.visionStatus);

  const ownedSet = useMemo(
    () => new Set(state.ownedAugments.map((a) => a.id)),
    [state.ownedAugments],
  );

  const filteredHeroes = useMemo(
    () => filterHeroes(catalog.heroes, heroQuery, 18),
    [catalog.heroes, heroQuery],
  );

  const filteredAugments = useMemo(
    () => filterAugments(catalog.augments, ownedSet, augQuery, augRarity, 24),
    [catalog.augments, ownedSet, augQuery, augRarity],
  );

  const augById = useMemo(
    () => new Map(catalog.augments.map((a) => [a.id, a])),
    [catalog.augments],
  );

  const toggleDraftAugment = (augmentId: string) => {
    setDraftOfferIds((prev) => {
      if (prev.includes(augmentId)) return prev.filter((id) => id !== augmentId);
      if (prev.length >= 4) return [...prev.slice(1), augmentId];
      return [...prev, augmentId];
    });
  };

  const commitDraftOffer = (isReroll = false) => {
    if (draftOfferIds.length === 0) return;
    onDispatch({ type: 'offer_cards', augmentIds: draftOfferIds, isReroll });
  };

  const dealRandom = useCallback(
    (count: 3 | 4, isReroll = false) => {
      const ids = pickRandomOffer(catalog.augments, ownedSet, count, augRarity);
      if (ids.length > 0) {
        setDraftOfferIds(ids);
        onDispatch({ type: 'offer_cards', augmentIds: ids, isReroll });
      }
    },
    [catalog.augments, ownedSet, augRarity, onDispatch],
  );

  const handleExportRoi = async () => {
    if (!onExportRoiDiagnostic) {
      setRoiNotice({
        kind: 'err',
        text: '当前环境未挂载 ROI 导出通道（请在 Tauri 桌面端使用）',
      });
      return;
    }
    try {
      const res = await onExportRoiDiagnostic();
      setRoiNotice({
        kind: 'ok',
        text: `已导出 ROI 校准图 (${res.resolution} · ${res.source}) → ${res.path}`,
      });
    } catch (err) {
      setRoiNotice({
        kind: 'err',
        text: err instanceof Error ? err.message : String(err),
      });
    }
  };

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      handleConsoleKeyDown(e, {
        activeElement: document.activeElement as HTMLElement | null,
        offeredAugments: state.offeredAugments,
        onClearQueries: () => {
          setHeroQuery('');
          setAugQuery('');
        },
        onFocusHeroSearch: () => heroSearchRef.current?.focus(),
        onLockAugment: (augmentId) => onDispatch({ type: 'lock_augment', augmentId }),
        onDealRandom: (count) => dealRandom(count, false),
      });
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [state.offeredAugments, onDispatch, dealRandom]);

  return (
    <div className="min-h-screen bg-[#060911] text-[#F3EFE6]">
      {/* Top Bar */}
      <header className="hx-glass-shell sticky top-0 z-20 border-x-0 border-t-0 px-5 py-3">
        <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="flex h-9 w-9 items-center justify-center rounded-lg border border-[#C8AA6E]/60 bg-gradient-to-br from-[#111E33] to-[#090D16] font-mono text-sm font-black text-[#0AC8B9]">
              HX
            </div>
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <h1 className="text-base font-extrabold tracking-wide text-[#F0E6D2]">
                  HexTactics · 海克斯大乱斗实时战术参谋
                </h1>
                <span
                  className={`inline-flex items-center gap-1 rounded-full border px-2.5 py-0.5 text-xs font-semibold ${
                    ui.byokConfigured
                      ? 'border-emerald-400/40 bg-emerald-500/15 text-emerald-200'
                      : 'border-[#0AC8B9]/35 bg-[#0AC8B9]/10 text-[#8FF6ED]'
                  }`}
                >
                  {ui.byokConfigured ? 'AI教练: BYOK已连接' : '引擎: 纯本地零延迟'}
                </span>
                {state.board.isDead && (state.board.respawnTimer ?? 0) > 0 && (
                  <span className="inline-flex items-center gap-1 rounded-full border border-amber-400/50 bg-amber-500/20 px-2.5 py-0.5 font-mono text-xs font-bold tabular-nums text-[#FDE68A]">
                    阵亡补装窗 · {(state.board.respawnTimer ?? 0).toFixed(0)}s 后复活
                  </span>
                )}
              </div>
              <p className="font-mono text-xs tabular-nums text-slate-300">
                零注入用户态 · Patch {catalog.patch} · 英雄库 {catalog.heroes.length} · 海克斯库 {catalog.augments.length} · 模式：{sensors.mode}
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {onSetUiScale && (
              <div className="inline-flex items-center gap-1 rounded-lg border border-[#0AC8B9]/35 bg-[#050810] p-1 text-xs">
                <span className="inline-flex items-center gap-1 px-1.5 font-semibold text-slate-300">
                  <Type className="h-3.5 w-3.5 text-[#0AC8B9]" />
                  字号:
                </span>
                {UI_SCALE_OPTIONS.map((opt) => (
                  <button
                    key={opt.id}
                    type="button"
                    onClick={() => onSetUiScale(opt.id)}
                    className={`rounded-md px-2 py-1 font-bold transition ${
                      uiScale === opt.id
                        ? 'bg-[#0AC8B9]/25 text-[#8FF6ED] ring-1 ring-[#0AC8B9]/60'
                        : 'text-slate-300 hover:text-white'
                    }`}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>
            )}

            <nav className="flex flex-wrap items-center gap-1 rounded-lg border border-[#C8AA6E]/25 bg-[#050810] p-1">
            <button
              type="button"
              onClick={() => setActiveTab('live')}
              className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-semibold transition ${
                activeTab === 'live'
                  ? 'bg-[#0AC8B9]/20 text-[#8FF6ED] ring-1 ring-[#0AC8B9]/50'
                  : 'text-slate-400 hover:text-white'
              }`}
            >
              <LayoutDashboard className="h-3.5 w-3.5" />
              参谋主控台 (Live Console)
            </button>
            <button
              type="button"
              onClick={() => setActiveTab('lab')}
              className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-semibold transition ${
                activeTab === 'lab'
                  ? 'bg-[#C8AA6E]/20 text-[#F0E6D2] ring-1 ring-[#C8AA6E]/50'
                  : 'text-slate-400 hover:text-white'
              }`}
            >
              <FlaskConical className="h-3.5 w-3.5" />
              局内实景演练 (16:9 Lab)
            </button>
            <button
              type="button"
              onClick={() => setActiveTab('inspector')}
              className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-semibold transition ${
                activeTab === 'inspector'
                  ? 'bg-emerald-500/20 text-emerald-200 ring-1 ring-emerald-400/50'
                  : 'text-slate-400 hover:text-white'
              }`}
            >
              <Layers className="h-3.5 w-3.5" />
              双浮窗独立检视 (Inspector)
            </button>
          </nav>
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-7xl p-5">
        {activeTab === 'live' && (
          <div className="flex flex-col gap-4">
            {/* Sensor Health Cards */}
            <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
              <div className="rounded-xl border border-white/10 bg-[#090D16] p-4">
                <div className="mb-1.5 flex items-center justify-between">
                  <span className="inline-flex items-center gap-2 text-xs font-bold text-[#F0E6D2]">
                    <Radio className="h-4 w-4 text-[#0AC8B9]" />
                    LiveClient 2999 实时对局接口
                  </span>
                  <span className={`inline-flex items-center gap-1.5 text-xs font-semibold ${liveBadge.text}`}>
                    <span className={`h-2 w-2 rounded-full ${liveBadge.dot}`} />
                    {liveBadge.label}
                  </span>
                </div>
                <p className="text-xs text-slate-400">{sensors.liveClientDetail}</p>
              </div>

              <div className="rounded-xl border border-white/10 bg-[#090D16] p-4">
                <div className="mb-1.5 flex items-center justify-between">
                  <span className="inline-flex items-center gap-2 text-xs font-bold text-[#F0E6D2]">
                    <ScanSearch className="h-4 w-4 text-[#C8AA6E]" />
                    Vision OCR 海克斯选牌识别
                  </span>
                  <span className={`inline-flex items-center gap-1.5 text-xs font-semibold ${visionBadge.text}`}>
                    <span className={`h-2 w-2 rounded-full ${visionBadge.dot}`} />
                    {visionBadge.label}
                  </span>
                </div>
                <p className="text-xs text-slate-400">{sensors.visionDetail}</p>
              </div>
            </div>

            {/* Quick Controls Bar */}
            <div className="flex flex-wrap items-center gap-2 rounded-xl border border-[#C8AA6E]/30 bg-[#090D16] p-3 text-xs">
              <button
                type="button"
                onClick={() => onDispatch({ type: 'set_overlay_interactive' })}
                className={`inline-flex items-center gap-1.5 rounded-md border px-3 py-1.5 font-semibold transition ${
                  ui.overlayInteractive
                    ? 'border-emerald-400/70 bg-emerald-500/20 text-emerald-200'
                    : 'border-slate-600/60 bg-[#0E1524] text-slate-200 hover:border-white/30'
                }`}
              >
                {ui.overlayInteractive ? <Unlock className="h-3.5 w-3.5" /> : <Lock className="h-3.5 w-3.5" />}
                Ctrl+Alt+C {ui.overlayInteractive ? '悬浮窗交互解锁' : '悬浮窗穿透防误触'}
              </button>

              <button
                type="button"
                onClick={() => onDispatch({ type: 'toggle_hud' })}
                className="inline-flex items-center gap-1.5 rounded-md border border-white/15 bg-[#0E1524] px-3 py-1.5 font-semibold text-slate-200 hover:border-[#0AC8B9]"
              >
                <Eye className="h-3.5 w-3.5 text-[#0AC8B9]" />
                Ctrl+Alt+H 选牌条：{ui.showHud ? '显示' : '隐藏'}
              </button>

              <button
                type="button"
                onClick={() => onDispatch({ type: 'toggle_drawer' })}
                className="inline-flex items-center gap-1.5 rounded-md border border-white/15 bg-[#0E1524] px-3 py-1.5 font-semibold text-slate-200 hover:border-[#0AC8B9]"
              >
                <Activity className="h-3.5 w-3.5 text-[#C8AA6E]" />
                Ctrl+Alt+T 战术抽屉：{ui.showDrawer ? '展开' : '折叠'}
              </button>

              <button
                type="button"
                onClick={() => onDispatch({ type: 'trigger_rescan' })}
                className="inline-flex items-center gap-1.5 rounded-md border border-[#0AC8B9]/40 bg-[#0AC8B9]/15 px-3 py-1.5 font-semibold text-[#8FF6ED] hover:bg-[#0AC8B9]/25"
              >
                <RefreshCw className="h-3.5 w-3.5" />
                Ctrl+Alt+O 手动重扫
              </button>

              <button
                type="button"
                onClick={() => void handleExportRoi()}
                className="inline-flex items-center gap-1.5 rounded-md border border-[#C8AA6E]/40 bg-[#C8AA6E]/15 px-3 py-1.5 font-semibold text-[#F0E6D2] hover:bg-[#C8AA6E]/25"
              >
                <Camera className="h-3.5 w-3.5 text-[#C8AA6E]" />
                导出 ROI 校准图
              </button>

              <button
                type="button"
                onClick={() => onDispatch({ type: 'set_band', band: state.band === 'all' ? 'top' : 'all' })}
                className="rounded-md border border-[#C8AA6E]/40 bg-[#C8AA6E]/15 px-3 py-1.5 font-semibold text-[#F0E6D2]"
              >
                胜率样本：{state.band === 'top' ? 'Top 5%' : '全分段 All'}
              </button>

              <button
                type="button"
                onClick={() =>
                  onDispatch({
                    type: 'update_board',
                    patch: {
                      isDead: !state.board.isDead,
                      respawnTimer: !state.board.isDead ? 28 : 0,
                    },
                  })
                }
                className={`inline-flex items-center gap-1.5 rounded-md border px-3 py-1.5 font-semibold transition ${
                  state.board.isDead
                    ? 'border-amber-400/70 bg-amber-500/20 text-amber-200'
                    : 'border-white/15 bg-[#0E1524] text-slate-200 hover:border-amber-400/50'
                }`}
              >
                <Clock className="h-3.5 w-3.5 text-amber-300" />
                {state.board.isDead ? '结束灰屏模拟' : '模拟灰屏补装'}
              </button>

              <button
                type="button"
                onClick={() => {
                  setDraftOfferIds([]);
                  onDispatch({ type: 'reset_match' });
                }}
                className="ml-auto inline-flex items-center gap-1.5 rounded-md border border-rose-500/40 bg-rose-500/10 px-3 py-1.5 font-semibold text-rose-200 hover:bg-rose-500/20"
              >
                <RotateCcw className="h-3.5 w-3.5" />
                重置对局
              </button>
            </div>

            {roiNotice && (
              <div
                className={`flex items-center justify-between gap-2 rounded-lg border px-3 py-2 text-xs ${
                  roiNotice.kind === 'ok'
                    ? 'border-emerald-400/40 bg-emerald-500/10 text-emerald-200'
                    : 'border-amber-400/40 bg-amber-500/10 text-amber-200'
                }`}
              >
                <span className="truncate font-mono">{roiNotice.text}</span>
                <button
                  type="button"
                  aria-label="关闭校准图提示"
                  onClick={() => setRoiNotice(null)}
                  className="shrink-0 rounded p-0.5 hover:bg-white/10"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            )}

            {/* Live Hero Selector & Manual Offer Composer */}
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
              {/* Searchable 173-Hero Selector */}
              <section className="rounded-xl border border-white/10 bg-[#090D16] p-4 lg:col-span-5">
                <div className="mb-2.5 flex items-center justify-between">
                  <span className="inline-flex items-center gap-1.5 text-xs font-bold text-[#F0E6D2]">
                    <Users className="h-4 w-4 text-[#0AC8B9]" />
                    全英雄实时检索 ({catalog.heroes.length})
                  </span>
                  <span className="font-mono text-[11px] tabular-nums text-slate-400">
                    当前：{plan.heroName} · WR {formatRatePct(plan.heroBaseWinRate)}
                  </span>
                </div>

                <div className="mb-2.5 flex items-center gap-2 rounded-lg border border-white/15 bg-[#050810] px-2.5 py-1.5">
                  <Search className="h-3.5 w-3.5 text-slate-400" />
                  <input
                    ref={heroSearchRef}
                    type="text"
                    aria-label="搜索英雄"
                    value={heroQuery}
                    onChange={(e) => setHeroQuery(e.target.value)}
                    placeholder="按 / 快速搜索 173 位英雄中文名 / 称号 / 英文 slug..."
                    className="w-full bg-transparent text-xs text-white outline-none placeholder:text-slate-500"
                  />
                  {heroQuery && (
                    <button
                      type="button"
                      aria-label="清空英雄搜索"
                      onClick={() => setHeroQuery('')}
                      className="rounded p-0.5 text-slate-400 hover:bg-white/10 hover:text-white"
                    >
                      <X className="h-3.5 w-3.5" />
                    </button>
                  )}
                </div>

                <div className="grid max-h-44 grid-cols-2 gap-1.5 overflow-y-auto pr-1 sm:grid-cols-3">
                  {filteredHeroes.map((h) => (
                    <button
                      key={h.id}
                      type="button"
                      onClick={() => onDispatch({ type: 'select_hero', heroId: h.id })}
                      className={`flex items-center gap-2 rounded-md border px-2 py-1.5 text-left text-xs transition ${
                        h.id === state.heroId
                          ? 'border-[#0AC8B9] bg-[#0AC8B9]/20 text-white'
                          : 'border-white/5 bg-[#0E1524] text-slate-200 hover:border-[#C8AA6E]/40'
                      }`}
                    >
                      <GameAvatar src={h.iconUrl} name={h.name} size="xs" />
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-1">
                          <span className="truncate font-semibold">{h.name}</span>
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
                        <div className="font-mono text-xs tabular-nums text-slate-300">
                          {formatRatePct(h.winRate)}
                        </div>
                      </div>
                    </button>
                  ))}
                </div>
              </section>

              {/* Manual Card Offer & Owned Augment Editor */}
              <section className="rounded-xl border border-white/10 bg-[#090D16] p-4 lg:col-span-7">
                <div className="mb-2.5 flex flex-wrap items-center justify-between gap-2">
                  <span className="inline-flex items-center gap-1.5 text-xs font-bold text-[#F0E6D2]">
                    <Wand2 className="h-4 w-4 text-[#C8AA6E]" />
                    手动发牌 & 已有海克斯编辑 ({catalog.augments.length} 库)
                  </span>
                  <div className="flex flex-wrap items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => dealRandom(3, false)}
                      className="rounded border border-[#0AC8B9]/40 bg-[#0AC8B9]/15 px-2 py-1 text-[11px] font-semibold text-[#8FF6ED] hover:bg-[#0AC8B9]/25"
                    >
                      随机 3 牌
                    </button>
                    <button
                      type="button"
                      onClick={() => dealRandom(4, false)}
                      className="rounded border border-[#C8AA6E]/40 bg-[#C8AA6E]/15 px-2 py-1 text-[11px] font-semibold text-[#F0E6D2] hover:bg-[#C8AA6E]/25"
                    >
                      随机 4 牌
                    </button>
                    <button
                      type="button"
                      disabled={draftOfferIds.length === 0}
                      onClick={() => commitDraftOffer(false)}
                      className="inline-flex items-center gap-1 rounded border border-emerald-400/50 bg-emerald-500/20 px-2.5 py-1 text-[11px] font-semibold text-emerald-200 transition hover:bg-emerald-500/30 disabled:cursor-not-allowed disabled:opacity-40"
                    >
                      <Sparkles className="h-3 w-3" />
                      发送已选 ({draftOfferIds.length}/4)
                    </button>
                  </div>
                </div>

                <div className="mb-2.5 flex flex-wrap items-center gap-2">
                  <div className="flex min-w-[180px] flex-1 items-center gap-2 rounded-lg border border-white/15 bg-[#050810] px-2.5 py-1.5">
                    <Search className="h-3.5 w-3.5 text-slate-400" />
                    <input
                      type="text"
                      aria-label="搜索海克斯"
                      value={augQuery}
                      onChange={(e) => setAugQuery(e.target.value)}
                      placeholder="搜索海克斯名称加入发牌草稿，或点 + 直接补录..."
                      className="w-full bg-transparent text-xs text-white outline-none placeholder:text-slate-500"
                    />
                    {augQuery && (
                      <button
                        type="button"
                        aria-label="清空海克斯搜索"
                        onClick={() => setAugQuery('')}
                        className="rounded p-0.5 text-slate-400 hover:bg-white/10 hover:text-white"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    )}
                  </div>
                  <div className="inline-flex rounded-md border border-white/10 bg-[#050810] p-0.5 text-[11px]">
                    {(['all', 'prismatic', 'gold', 'silver'] as const).map((r) => (
                      <button
                        key={r}
                        type="button"
                        onClick={() => setAugRarity(r)}
                        className={`rounded px-2 py-1 font-semibold transition ${
                          augRarity === r
                            ? 'bg-[#C8AA6E]/25 text-[#F0E6D2]'
                            : 'text-slate-400 hover:text-white'
                        }`}
                      >
                        {r === 'all' ? '全部' : r === 'prismatic' ? '棱彩' : r === 'gold' ? '黄金' : '白银'}
                      </button>
                    ))}
                  </div>
                </div>

                {draftOfferIds.length > 0 && (
                  <div className="mb-2 flex flex-wrap items-center gap-1.5 rounded-lg border border-[#0AC8B9]/30 bg-[#050810] px-2.5 py-1.5 text-[11px]">
                    <span className="text-slate-400">待发牌草稿：</span>
                    {draftOfferIds.map((id) => {
                      const aug = augById.get(id);
                      if (!aug) return null;
                      return (
                        <AugmentBadge
                          key={id}
                          name={aug.name}
                          rarity={aug.rarity}
                          removable
                          onRemove={() => toggleDraftAugment(id)}
                        />
                      );
                    })}
                  </div>
                )}

                <div className="flex max-h-28 flex-wrap gap-1.5 overflow-y-auto pr-1">
                  {filteredAugments.map((aug) => {
                    const selected = draftOfferIds.includes(aug.id);
                    return (
                      <div
                        key={aug.id}
                        className={`hx-aug-tooltip-wrap inline-flex items-center rounded-md border text-[11px] transition ${
                          selected
                            ? 'border-[#0AC8B9] bg-[#0AC8B9]/20 text-white'
                            : 'border-white/10 bg-[#0E1524] text-slate-200 hover:border-[#C8AA6E]/45'
                        }`}
                      >
                        <button
                          type="button"
                          onClick={() => toggleDraftAugment(aug.id)}
                          className="inline-flex items-center gap-1.5 px-2 py-1 font-medium"
                          title={aug.desc || '加入/移出 3~4 牌候选草稿'}
                        >
                          {aug.iconUrl ? (
                            <img
                              src={aug.iconUrl}
                              alt={aug.name}
                              loading="lazy"
                              className="h-4 w-4 rounded object-cover"
                            />
                          ) : (
                            <Gem className="h-3.5 w-3.5 text-[#0AC8B9]" />
                          )}
                          <span>{aug.name}</span>
                        </button>
                        <button
                          type="button"
                          onClick={() => onDispatch({ type: 'lock_augment', augmentId: aug.id })}
                          className="border-l border-white/10 px-1.5 py-1 text-[#0AC8B9] hover:bg-[#0AC8B9]/20"
                          title="直接补录为已拥有海克斯"
                        >
                          <Plus className="h-3 w-3" />
                        </button>
                        {aug.desc && (
                          <div className="hx-aug-tooltip" role="tooltip">
                            <div className="mb-0.5 font-bold text-[#9DF7F0]">{aug.name}</div>
                            <div>{aug.desc}</div>
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              </section>
            </div>

            {/* Live Plan Mirror */}
            <div className="flex flex-col items-start gap-4 lg:flex-row">
              <div className="min-w-0 flex-1 rounded-xl border border-white/10 bg-[#090D16] p-4">
                <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                  <h2 className="text-base font-bold text-[#F0E6D2]">当前战术方案实时镜像</h2>
                  <span className="text-xs text-slate-300">
                    全鼠标点击交互：点选海克斯卡 · 右侧一键切流派 · 点选敌方近战数 · 点击装备标记已出
                  </span>
                </div>
                <CardsHud
                  plan={plan}
                  overlayInteractive={ui.overlayInteractive}
                  onLockCard={(augmentId) => onDispatch({ type: 'lock_augment', augmentId })}
                  onToggleInteractive={() => onDispatch({ type: 'set_overlay_interactive' })}
                  onRescan={() => onDispatch({ type: 'trigger_rescan' })}
                  onDismissOffer={() => onDispatch({ type: 'dismiss_offer' })}
                  onSimulateDeal={() => dealRandom(3, false)}
                />

                {((plan.starterBuilds?.[0]?.length ?? 0) > 0 || (plan.recommendedBoots?.length ?? 0) > 0) && (
                  <div className="mt-4 grid grid-cols-1 gap-3 border-t border-white/10 pt-3 sm:grid-cols-2">
                    {(plan.starterBuilds?.[0]?.length ?? 0) > 0 && (
                      <div className="rounded-xl border border-white/[0.08] bg-[#050810] p-3">
                        <div className="mb-1.5 text-xs font-bold text-[#9DF7F0]">海斗出门装</div>
                        <div className="flex flex-wrap gap-1.5">
                          {plan.starterBuilds![0]!.map((item) => (
                            <span
                              key={item.id}
                              className="inline-flex items-center gap-1.5 rounded-lg border border-white/10 bg-[#0E1524] px-2 py-1 text-xs text-slate-200"
                            >
                              <img src={item.iconUrl} alt={item.name} className="h-4 w-4 rounded object-cover" />
                              <span>{item.name}</span>
                              <span className="font-mono text-[10px] text-[#F0D598]">{item.gold}G</span>
                            </span>
                          ))}
                        </div>
                      </div>
                    )}
                    {(plan.recommendedBoots?.length ?? 0) > 0 && (
                      <div className="rounded-xl border border-white/[0.08] bg-[#050810] p-3">
                        <div className="mb-1.5 inline-flex items-center gap-1 text-xs font-bold text-[#F0D598]">
                          <Footprints className="h-3.5 w-3.5 text-[#0AC8B9]" />
                          本命鞋推荐
                        </div>
                        <div className="flex flex-wrap gap-1.5">
                          {plan.recommendedBoots!.slice(0, 2).map((boot) => (
                            <span
                              key={boot.id}
                              className="inline-flex items-center gap-1.5 rounded-lg border border-[#F0D598]/25 bg-[#F0D598]/10 px-2 py-1 text-xs text-[#F3EFE6]"
                            >
                              <img src={boot.iconUrl} alt={boot.name} className="h-4 w-4 rounded object-cover" />
                              <span>{boot.name}</span>
                              <span className="font-mono text-[10px] text-[#F0D598]">{boot.gold}G</span>
                            </span>
                          ))}
                        </div>
                      </div>
                    )}
                  </div>
                )}
              </div>

              <div className="w-full shrink-0 lg:w-[396px]">
                <TacticsDrawer
                  projection={projection}
                  catalog={catalog}
                  collapsed={!ui.showDrawer}
                  onToggleCollapse={() => onDispatch({ type: 'toggle_drawer' })}
                  onSelectHero={(heroId) => onDispatch({ type: 'select_hero', heroId })}
                  onSetBand={(band) => onDispatch({ type: 'set_band', band })}
                  onSelectTrack={(trackId) => onDispatch({ type: 'select_track', trackId })}
                  onLockAugment={(augmentId) => onDispatch({ type: 'lock_augment', augmentId })}
                  onRemoveAugment={(augmentId) => onDispatch({ type: 'remove_augment', augmentId })}
                  onReplaceLastAugment={(augmentId) => onDispatch({ type: 'replace_last_augment', augmentId })}
                  onToggleOwnedItem={(itemId) => onDispatch({ type: 'toggle_owned_item', itemId })}
                  onSetEnemyMeleeCount={(count) => onDispatch({ type: 'set_enemy_melee_count', count })}
                  onToggleThreatTag={(tag) => onDispatch({ type: 'toggle_threat_tag', tag })}
                  onToggleInteractive={() => onDispatch({ type: 'set_overlay_interactive' })}
                  uiScale={uiScale}
                  onCycleUiScale={onCycleUiScale}
                />
              </div>
            </div>
          </div>
        )}

        {activeTab === 'lab' && (
          <BattlegroundsWorkbench
            projection={projection}
            catalog={catalog}
            onDispatch={onDispatch}
          />
        )}

        {activeTab === 'inspector' && (
          <OverlayInspector
            projection={projection}
            catalog={catalog}
            onDispatch={onDispatch}
          />
        )}
      </main>
    </div>
  );
}
