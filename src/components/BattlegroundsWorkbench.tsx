import { Coins, Flame, HeartPulse, RefreshCw, ShieldAlert, Skull } from 'lucide-react';
import { pickRandomOffer } from '../bridge/catalogHelpers';
import type { CatalogSnapshot, SessionCommand, SessionProjection } from '../types/session';
import { CardsHud } from './CardsHud';
import { TacticsDrawer } from './TacticsDrawer';

interface BattlegroundsWorkbenchProps {
  projection: SessionProjection;
  catalog: CatalogSnapshot;
  onDispatch: (command: SessionCommand) => void;
}

export function BattlegroundsWorkbench({
  projection,
  catalog,
  onDispatch,
}: BattlegroundsWorkbenchProps) {
  const { state, plan, ui } = projection;

  const hasHeartsteel = state.board.enemies.filter((e) => e.itemIds.includes('3084')).length >= 2;
  const hasFedSoraka = state.board.enemies.some((e) =>
    /soraka|索拉卡|众星之子/i.test(e.championName),
  );

  const toggleHeartsteel = () => {
    const others = state.board.enemies.filter((e) => !e.itemIds.includes('3084'));
    const nextEnemies = hasHeartsteel
      ? others
      : [
          ...others,
          { championName: 'Aatrox', kills: 7, itemIds: ['3084'] },
          { championName: 'DrMundo', kills: 5, itemIds: ['3084'] },
        ];
    onDispatch({ type: 'update_board', patch: { enemies: nextEnemies } });
  };

  const toggleSoraka = () => {
    const others = state.board.enemies.filter(
      (e) => !/soraka|索拉卡|众星之子/i.test(e.championName),
    );
    const nextEnemies = hasFedSoraka
      ? others
      : [...others, { championName: 'Soraka', kills: 4, itemIds: ['3107'] }];
    onDispatch({
      type: 'update_board',
      patch: { enemies: nextEnemies, allyHasAntiHeal: hasFedSoraka },
    });
  };

  const simulateOffer = (isReroll: boolean, count: 3 | 4 = 3) => {
    const owned = new Set(state.ownedAugments.map((a) => a.id));
    const offered = pickRandomOffer(catalog.augments, owned, count);
    if (offered.length > 0) {
      onDispatch({ type: 'offer_cards', augmentIds: offered, isReroll });
    }
  };

  return (
    <div className="flex flex-col gap-4">
      {/* Presets Strip */}
      <div className="rounded-xl border border-[#C8AA6E]/30 bg-[#090D16] p-3.5">
        <div className="mb-2.5 flex flex-wrap items-center justify-between gap-2">
          <span className="inline-flex items-center gap-1.5 text-xs font-bold text-[#F0E6D2]">
            <Flame className="h-4 w-4 text-[#C8AA6E]" />
            实战剧本预设（一键验证决策引擎与反制逻辑）
          </span>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => simulateOffer(false, 3)}
              className="rounded-md border border-[#0AC8B9]/40 bg-[#0AC8B9]/15 px-2.5 py-1 text-[11px] font-semibold text-[#8FF6ED] hover:bg-[#0AC8B9]/25"
            >
              模拟 3 选 1
            </button>
            <button
              type="button"
              onClick={() => simulateOffer(false, 4)}
              className="rounded-md border border-[#C8AA6E]/40 bg-[#C8AA6E]/15 px-2.5 py-1 text-[11px] font-semibold text-[#F0E6D2] hover:bg-[#C8AA6E]/25"
            >
              模拟 4 选 1
            </button>
            <button
              type="button"
              onClick={() => simulateOffer(true, 3)}
              className="inline-flex items-center gap-1 rounded-md border border-amber-400/40 bg-amber-500/15 px-2.5 py-1 text-[11px] font-semibold text-amber-200 hover:bg-amber-500/25"
            >
              <RefreshCw className="h-3 w-3" />
              模拟刷新 (Reroll)
            </button>
          </div>
        </div>

        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-5">
          {catalog.presets.map((preset) => (
            <button
              key={preset.id}
              type="button"
              onClick={() => onDispatch({ type: 'load_preset', presetId: preset.id })}
              className="flex flex-col items-start rounded-lg border border-white/10 bg-[#0E1524] p-2.5 text-left transition hover:border-[#0AC8B9]/60 hover:bg-[#131D31]"
            >
              <span className="text-xs font-bold text-[#F0E6D2]">{preset.label}</span>
              <span className="mt-0.5 line-clamp-2 text-[10px] text-slate-400">{preset.subtitle}</span>
            </button>
          ))}
        </div>
      </div>

      {/* Interactive Board Controls */}
      <div className="flex flex-wrap items-center gap-3 rounded-xl border border-white/10 bg-[#090D16] px-4 py-3 text-xs">
        <label className="flex items-center gap-2 text-slate-200">
          <Coins className="h-4 w-4 text-amber-300" />
          <span className="w-14 font-mono font-bold tabular-nums text-amber-300">
            {state.board.currentGold}G
          </span>
          <input
            type="range"
            min={0}
            max={4000}
            step={50}
            value={state.board.currentGold}
            onChange={(e) =>
              onDispatch({ type: 'update_board', patch: { currentGold: Number(e.target.value) } })
            }
            className="w-36 accent-[#0AC8B9]"
          />
        </label>

        <button
          type="button"
          onClick={() => onDispatch({ type: 'update_board', patch: { isDead: !state.board.isDead } })}
          className={`inline-flex items-center gap-1.5 rounded-md border px-2.5 py-1 font-semibold transition ${
            state.board.isDead
              ? 'border-amber-400/70 bg-amber-500/20 text-amber-200'
              : 'border-white/15 bg-white/5 text-slate-300 hover:border-white/30'
          }`}
        >
          <Skull className="h-3.5 w-3.5" />
          {state.board.isDead ? '已阵亡（灰屏购物激活）' : '存活状态'}
        </button>

        <button
          type="button"
          onClick={toggleHeartsteel}
          className={`inline-flex items-center gap-1.5 rounded-md border px-2.5 py-1 font-semibold transition ${
            hasHeartsteel
              ? 'border-rose-400/70 bg-rose-500/20 text-rose-200'
              : 'border-white/15 bg-white/5 text-slate-300 hover:border-white/30'
          }`}
        >
          <ShieldAlert className="h-3.5 w-3.5" />
          敌方双心之钢
        </button>

        <button
          type="button"
          onClick={toggleSoraka}
          className={`inline-flex items-center gap-1.5 rounded-md border px-2.5 py-1 font-semibold transition ${
            hasFedSoraka
              ? 'border-rose-400/70 bg-rose-500/20 text-rose-200'
              : 'border-white/15 bg-white/5 text-slate-300 hover:border-white/30'
          }`}
        >
          <HeartPulse className="h-3.5 w-3.5" />
          敌方肥奶妈 (缺重伤)
        </button>
      </div>

      {/* 16:9 Live Overlay Stage Preview */}
      <div className="relative overflow-hidden rounded-xl border border-[#C8AA6E]/35 bg-gradient-to-br from-[#070B14] via-[#0B1424] to-[#050810] p-4">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2 text-[11px] text-slate-400">
          <span>嚎哭深渊 16:9 实时悬浮窗演练舞台（与桌面双悬浮窗共享同一份 Rust Authoritative Session）</span>
          <span className="font-mono tabular-nums text-[#0AC8B9]">Patch {catalog.patch}</span>
        </div>

        <div className="flex flex-col items-start gap-4 lg:flex-row">
          <div className="min-w-0 flex-1">
            {ui.showHud ? (
              <CardsHud
                plan={plan}
                overlayInteractive={ui.overlayInteractive}
                onLockCard={(augmentId) => onDispatch({ type: 'lock_augment', augmentId })}
                onToggleInteractive={() => onDispatch({ type: 'set_overlay_interactive' })}
                onSimulateDeal={() => simulateOffer(false, 3)}
              />
            ) : (
              <div className="flex h-40 items-center justify-center rounded-lg border border-dashed border-white/15 text-xs text-slate-400">
                选牌条已隐藏（按 Ctrl+Alt+H 重新显示）
              </div>
            )}
          </div>

          <div className="shrink-0">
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
