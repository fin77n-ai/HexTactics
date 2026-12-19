import {
  Eye,
  Layers,
  Lock,
  RefreshCw,
  Skull,
  Sparkles,
  Trash2,
  Unlock,
} from 'lucide-react';
import { useState } from 'react';
import { pickShowcaseOffer } from '../bridge/catalogHelpers';
import type {
  AugmentRarity,
  CatalogSnapshot,
  SessionCommand,
  SessionProjection,
} from '../types/session';
import { CardsHud } from './CardsHud';
import { TacticsDrawer } from './TacticsDrawer';

interface OverlayInspectorProps {
  projection: SessionProjection;
  catalog: CatalogSnapshot;
  onDispatch: (command: SessionCommand) => void;
}

export function OverlayInspector({
  projection,
  catalog,
  onDispatch,
}: OverlayInspectorProps) {
  const { state, plan, ui } = projection;
  const [cardCount, setCardCount] = useState<3 | 4>(3);

  const ownedSet = new Set(state.ownedAugments.map((a) => a.id));

  const applyShowcase = (
    count: 3 | 4,
    variant: 'mixed' | AugmentRarity | 'low_ev',
    isReroll = false,
  ) => {
    setCardCount(count);
    const ids = pickShowcaseOffer(catalog.augments, ownedSet, count, variant);
    if (ids.length > 0) {
      onDispatch({ type: 'offer_cards', augmentIds: ids, isReroll });
    }
  };

  return (
    <div className="flex flex-col gap-4">
      {/* Inspector Toolbar */}
      <div className="rounded-xl border border-[#C8AA6E]/30 bg-[#090D16] p-4">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Layers className="h-4 w-4 text-[#0AC8B9]" />
            <h2 className="text-xs font-bold tracking-wide text-[#F0E6D2]">
              双浮窗独立检视 (Overlay Inspector)
            </h2>
          </div>
          <span className="font-mono text-[11px] tabular-nums text-slate-400">
            实时同步 Rust Session · 无需启动 Windows 客户端即可逐像素验收双浮窗
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-2 text-xs">
          {/* 3-card vs 4-card */}
          <div className="inline-flex rounded-md border border-white/10 bg-[#050810] p-0.5">
            <button
              type="button"
              onClick={() => applyShowcase(3, 'mixed')}
              className={`rounded px-2.5 py-1 text-[11px] font-semibold transition ${
                cardCount === 3
                  ? 'bg-[#0AC8B9]/20 text-[#8FF6ED] ring-1 ring-[#0AC8B9]/45'
                  : 'text-slate-400 hover:text-white'
              }`}
            >
              3 牌布局
            </button>
            <button
              type="button"
              onClick={() => applyShowcase(4, 'mixed')}
              className={`rounded px-2.5 py-1 text-[11px] font-semibold transition ${
                cardCount === 4
                  ? 'bg-[#0AC8B9]/20 text-[#8FF6ED] ring-1 ring-[#0AC8B9]/45'
                  : 'text-slate-400 hover:text-white'
              }`}
            >
              4 牌布局
            </button>
          </div>

          <button
            type="button"
            onClick={() => applyShowcase(cardCount, 'silver')}
            className="rounded-md border border-slate-500/40 bg-slate-500/15 px-2.5 py-1 text-[11px] font-semibold text-slate-200 hover:border-slate-300/60"
          >
            白银视觉
          </button>
          <button
            type="button"
            onClick={() => applyShowcase(cardCount, 'gold')}
            className="rounded-md border border-amber-400/45 bg-amber-500/15 px-2.5 py-1 text-[11px] font-semibold text-amber-200 hover:border-amber-300/70"
          >
            黄金视觉
          </button>
          <button
            type="button"
            onClick={() => applyShowcase(cardCount, 'prismatic')}
            className="rounded-md border border-cyan-400/45 bg-cyan-500/15 px-2.5 py-1 text-[11px] font-semibold text-cyan-200 hover:border-cyan-300/70"
          >
            棱彩视觉
          </button>
          <button
            type="button"
            onClick={() => applyShowcase(cardCount, 'low_ev', true)}
            className="inline-flex items-center gap-1 rounded-md border border-amber-400/50 bg-amber-500/15 px-2.5 py-1 text-[11px] font-semibold text-amber-200 hover:bg-amber-500/25"
          >
            <RefreshCw className="h-3 w-3" />
            检验刷新 EV 横幅
          </button>
          <button
            type="button"
            onClick={() => onDispatch({ type: 'offer_cards', augmentIds: [] })}
            className="inline-flex items-center gap-1 rounded-md border border-white/15 bg-white/5 px-2.5 py-1 text-[11px] font-semibold text-slate-300 hover:border-white/30"
          >
            <Trash2 className="h-3 w-3" />
            空态检视
          </button>
        </div>
      </div>

      {/* Side-by-Side Zoomed Inspection */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        {/* Left: CardsHud */}
        <div className="flex flex-col rounded-xl border border-[#C8AA6E]/30 bg-[#090D16] p-4 xl:col-span-7">
          <div className="mb-3 flex flex-wrap items-center justify-between gap-2 border-b border-white/10 pb-2.5">
            <div className="flex items-center gap-2">
              <Sparkles className="h-4 w-4 text-[#0AC8B9]" />
              <span className="text-xs font-bold text-[#F0E6D2]">CardsHud · 顶部海克斯评分条</span>
            </div>
            <div className="flex items-center gap-2 text-[11px] tabular-nums text-slate-400">
              <span>候选数：{plan.scoredCards.length}</span>
              <span>·</span>
              <span>Reroll：{plan.shouldReroll ? '建议刷新' : '直接锁定'}</span>
            </div>
          </div>

          <div className="flex flex-1 flex-col justify-center rounded-lg border border-white/10 bg-[radial-gradient(circle_at_top,_rgba(10,200,185,0.08),_rgba(5,8,16,0.95)_70%)] p-4">
            <CardsHud
              plan={plan}
              overlayInteractive={ui.overlayInteractive}
              onLockCard={(augmentId) => onDispatch({ type: 'lock_augment', augmentId })}
              onToggleInteractive={() => onDispatch({ type: 'set_overlay_interactive' })}
              onSimulateDeal={() => applyShowcase(cardCount, 'mixed')}
            />
          </div>
        </div>

        {/* Right: TacticsDrawer */}
        <div className="flex flex-col rounded-xl border border-[#C8AA6E]/30 bg-[#090D16] p-4 xl:col-span-5">
          <div className="mb-3 flex flex-wrap items-center justify-between gap-2 border-b border-white/10 pb-2.5">
            <div className="flex items-center gap-2">
              <Eye className="h-4 w-4 text-[#C8AA6E]" />
              <span className="text-xs font-bold text-[#F0E6D2]">TacticsDrawer · 右侧战术抽屉</span>
            </div>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => onDispatch({ type: 'set_overlay_interactive' })}
                className={`inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[10px] font-semibold transition ${
                  ui.overlayInteractive
                    ? 'border-emerald-400/60 bg-emerald-500/20 text-emerald-200'
                    : 'border-slate-600/60 bg-[#0E1524] text-slate-300'
                }`}
              >
                {ui.overlayInteractive ? (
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

              <button
                type="button"
                onClick={() => onDispatch({ type: 'update_board', patch: { isDead: !state.board.isDead } })}
                className={`inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[10px] font-semibold transition ${
                  state.board.isDead
                    ? 'border-amber-400/60 bg-amber-500/20 text-amber-200'
                    : 'border-white/15 bg-[#0E1524] text-slate-300'
                }`}
              >
                <Skull className="h-3 w-3" />
                {state.board.isDead ? '灰屏模式' : '存活模式'}
              </button>
            </div>
          </div>

          <div className="flex flex-1 items-start justify-center rounded-lg border border-white/10 bg-[radial-gradient(circle_at_top,_rgba(200,170,110,0.08),_rgba(5,8,16,0.95)_70%)] p-4">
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
              onToggleInteractive={() => onDispatch({ type: 'set_overlay_interactive' })}
            />
          </div>
        </div>
      </div>
    </div>
  );
}
