import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { createBrowserFallback } from '../bridge/browserFallback';
import { ConsoleWorkspace } from '../components/ConsoleWorkspace';
import { TacticsDrawer } from '../components/TacticsDrawer';
import type { SessionProjection } from '../types/session';

describe('Swarm-Glass-UI: Frosted Glass Aesthetics, 2-Tab TacticsDrawer & Minimalist ConsoleWorkspace', () => {
  it('TacticsDrawer defaults to 实时出装 tab, floors fractional gold, and shows + 补录海克斯 when S1 is empty past 20s', () => {
    const fb = createBrowserFallback();
    const base = fb.getSession();
    const catalog = fb.getCatalog();

    const proj: SessionProjection = {
      ...base,
      state: {
        ...base.state,
        ownedAugments: [],
        offeredAugments: ['1029', '1225', '1045'],
        board: {
          ...base.state.board,
          currentGold: 1954.89,
          gameTimeSeconds: 45,
        },
      },
    };

    const itemsHtml = renderToStaticMarkup(
      <TacticsDrawer
        projection={proj}
        catalog={catalog}
        onSelectHero={vi.fn()}
        onSetBand={vi.fn()}
        onSelectTrack={vi.fn()}
        onLockAugment={vi.fn()}
        onRemoveAugment={vi.fn()}
        compactOverlay
      />,
    );

    expect(itemsHtml).toContain('hx-frosted-shell');
    expect(itemsHtml).toContain('data-testid="drawer-tab-items"');
    expect(itemsHtml).toContain('data-testid="drawer-tab-tracks"');
    expect(itemsHtml).toContain('data-testid="drawer-page-items"');
    expect(itemsHtml).not.toContain('data-testid="drawer-page-tracks"');
    expect(itemsHtml).toContain('data-testid="tracks-offer-badge"');
    // Integer gold formatting (no .89)
    expect(itemsHtml).toContain('1954G');
    expect(itemsHtml).not.toContain('1954.89G');
    // S1 missing prompt
    expect(itemsHtml).toContain('+ 补录海克斯');

    const tracksHtml = renderToStaticMarkup(
      <TacticsDrawer
        projection={proj}
        catalog={catalog}
        defaultTab="tracks"
        onSelectHero={vi.fn()}
        onSetBand={vi.fn()}
        onSelectTrack={vi.fn()}
        onLockAugment={vi.fn()}
        onRemoveAugment={vi.fn()}
        compactOverlay
      />,
    );

    expect(tracksHtml).toContain('data-testid="drawer-page-tracks"');
    expect(tracksHtml).toContain('data-testid="drawer-add-augment-btn"');
    expect(tracksHtml).toContain('智能最优 · 实时动态');

    fb.dispose();
  });

  it('ConsoleWorkspace removes Lab/Inspector tabs and raw error dumps, renders friendly Chinese status pills and Idle Lookup', () => {
    const fb = createBrowserFallback();
    const base = fb.getSession();
    const catalog = fb.getCatalog();

    const idleProj: SessionProjection = {
      ...base,
      state: {
        ...base.state,
        hasLiveMatch: false,
      },
      sensors: {
        ...base.sensors,
        liveClientStatus: 'offline',
        liveClientDetail: '2999 unreachable: error sending request for url https://127.0.0.1:2999',
        lcuStatus: 'idle',
        lcuDetail: '等待大厅',
      },
      champSelect: null,
    };

    const html = renderToStaticMarkup(
      <ConsoleWorkspace
        projection={idleProj}
        catalog={catalog}
        onDispatch={vi.fn()}
      />,
    );

    expect(html).toContain('HexTactics 海克斯大乱斗参谋');
    expect(html).toContain('hx-frosted-shell');
    expect(html).not.toContain('局内实景演练');
    expect(html).not.toContain('双浮窗独立检视');
    expect(html).not.toContain('2999 unreachable');
    expect(html).toContain('data-testid="status-pill-lcu"');
    expect(html).toContain('等待大厅');
    expect(html).toContain('data-testid="status-pill-live"');
    expect(html).toContain('对局待机');
    expect(html).toContain('data-testid="status-pill-vision"');
    expect(html).toContain('自动就绪');
    expect(html).toContain('data-testid="console-idle-lookup"');

    fb.dispose();
  });

  it('ConsoleWorkspace automatically switches to Champ Select Bench Swap Radar when champSelect.active is true', () => {
    const fb = createBrowserFallback();
    const base = fb.getSession();
    const catalog = fb.getCatalog();

    const champSelectProj: SessionProjection = {
      ...base,
      state: {
        ...base.state,
        hasLiveMatch: false,
      },
      sensors: {
        ...base.sensors,
        lcuStatus: 'ok',
        lcuDetail: '选人中',
      },
      champSelect: {
        active: true,
        phase: 'FINALIZATION',
        timeLeftSec: 38,
        currentHero: {
          heroId: 'hero-1',
          name: '伊泽瑞尔',
          title: '探险家',
          iconUrl: 'https://game.gtimg.cn/images/lol/act/img/champion/Ezreal.png',
          winRate: 0.505,
          pickRate: 0.08,
          tier: 2,
          isCurrentPick: true,
          deltaVsCurrent: 0,
        },
        benchHeroes: [
          {
            heroId: 'hero-2',
            name: '布兰德',
            title: '复仇焰魂',
            iconUrl: 'https://game.gtimg.cn/images/lol/act/img/champion/Brand.png',
            winRate: 0.568,
            pickRate: 0.06,
            tier: 1,
            isCurrentPick: false,
            deltaVsCurrent: 0.063,
          },
        ],
        bestSwapHeroId: 'hero-2',
        swapAdvice: '推荐秒抢备战席【布兰德】 胜率 +6.3%',
      },
    };

    const html = renderToStaticMarkup(
      <ConsoleWorkspace
        projection={champSelectProj}
        catalog={catalog}
        onDispatch={vi.fn()}
      />,
    );

    expect(html).toContain('选人中');
    expect(html).toContain('data-testid="console-champ-select-radar"');
    expect(html).toContain('选人备战席胜率雷达');
    expect(html).toContain('倒计时 38s');
    expect(html).toContain('推荐秒抢备战席【布兰德】 胜率 +6.3%');
    expect(html).toContain('布兰德');

    fb.dispose();
  });
});
