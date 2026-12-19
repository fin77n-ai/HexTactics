import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { createBrowserFallback } from '../bridge/browserFallback';
import { CardsHud } from '../components/CardsHud';
import { ConsoleWorkspace } from '../components/ConsoleWorkspace';
import { resolveDrawerAutoTab, TacticsDrawer, type DrawerTab } from '../components/TacticsDrawer';
import type { SessionProjection } from '../types/session';

describe('Wave 3 UI: Zero-Occlusion CardsHud, Grayscreen, Starter/Boots, Augment Desc & Champ Select Radar', () => {
  it('renders zero-occlusion compact CardsHud with iconUrl, #1 必拿, OP badge and WR delta', () => {
    const fb = createBrowserFallback();
    const proj = fb.getSession();

    const planWithIcons = {
      ...proj.plan,
      scoredCards: proj.plan.scoredCards.map((c, idx) => ({
        ...c,
        iconUrl: `https://game.gtimg.cn/images/lol/act/img/augment/${c.augmentId}.png`,
        opggEndorsed: idx === 0,
        desc: `测试海克斯数值说明 ${idx + 1}`,
      })),
    };

    const html = renderToStaticMarkup(
      <CardsHud
        plan={planWithIcons}
        overlayInteractive={false}
        onLockCard={vi.fn()}
        onRescan={vi.fn()}
        onDismissOffer={vi.fn()}
        compactOverlay
      />,
    );

    expect(html).toContain('data-testid="cards-hud-compact"');
    expect(html).toContain('hx-pill-card');
    expect(html).toContain('#1 必拿');
    expect(html).toContain('OP');
    expect(html).toContain('https://game.gtimg.cn/images/lol/act/img/augment/');
    expect(html).toContain('胜率 59.6%');
    expect(html).toContain('+4.8%');

    fb.dispose();
  });

  it('renders TacticsDrawer Grayscreen banner, Starter/Boots, Augment desc & Champ Select Bench Radar', () => {
    const fb = createBrowserFallback();
    const base = fb.getSession();
    const catalog = fb.getCatalog();

    const richProjection: SessionProjection = {
      ...base,
      state: {
        ...base.state,
        ownedAugments: [
          {
            id: '1029',
            name: '虚幻武器',
            rarity: 'prismatic',
            iconUrl: 'https://game.gtimg.cn/images/lol/act/img/augment/1029.png',
            desc: '技能命中触发100%攻击特效，冷却0.5秒。',
          },
        ],
        board: {
          ...base.state.board,
          isDead: true,
          respawnTimer: 23.2,
          gameTimeSeconds: 30,
          ownedItems: [],
        },
      },
      ui: {
        ...base.ui,
        shopWindowMode: 'grayscreen',
      },
      plan: {
        ...base.plan,
        starterBuilds: [
          [
            {
              id: '3112',
              name: '守护者法球',
              gold: 950,
              iconUrl: 'https://game.gtimg.cn/images/lol/act/img/item/3112.png',
            },
          ],
        ],
        recommendedBoots: [
          {
            id: '3020',
            name: '法师之靴',
            gold: 1100,
            iconUrl: 'https://game.gtimg.cn/images/lol/act/img/item/3020.png',
          },
        ],
        recommendedTracks: base.plan.recommendedTracks.map((t, i) =>
          i === 0
            ? {
                ...t,
                targetAugments: [
                  {
                    id: '1029',
                    name: '虚幻武器',
                    rarity: 'prismatic',
                    iconUrl: 'https://game.gtimg.cn/images/lol/act/img/augment/1029.png',
                    desc: '技能命中触发100%攻击特效，冷却0.5秒。',
                  },
                ],
              }
            : t,
        ),
      },
      champSelect: {
        active: true,
        phase: 'FINALIZATION',
        timeLeftSec: 42,
        currentHero: {
          heroId: 'hero-current',
          name: '伊泽瑞尔',
          title: '探险家',
          iconUrl: 'https://game.gtimg.cn/images/lol/act/img/champion/Ezreal.png',
          winRate: 0.512,
          pickRate: 0.08,
          tier: 2,
          isCurrentPick: true,
          deltaVsCurrent: 0,
        },
        benchHeroes: [
          {
            heroId: 'hero-bench-1',
            name: '布兰德',
            title: '复仇焰魂',
            iconUrl: 'https://game.gtimg.cn/images/lol/act/img/champion/Brand.png',
            winRate: 0.568,
            pickRate: 0.06,
            tier: 1,
            isCurrentPick: false,
            deltaVsCurrent: 0.056,
          },
        ],
        bestSwapHeroId: 'hero-bench-1',
        swapAdvice: '建议立即换取布兰德（Mayhem 胜率 +5.6%）',
      },
    };

    const html = renderToStaticMarkup(
      <TacticsDrawer
        projection={richProjection}
        catalog={catalog}
        collapsed={false}
        onToggleCollapse={vi.fn()}
        onTogglePin={vi.fn()}
        onSelectHero={vi.fn()}
        onSetBand={vi.fn()}
        onSelectTrack={vi.fn()}
        onLockAugment={vi.fn()}
        onRemoveAugment={vi.fn()}
        compactOverlay
      />,
    );

    // Grayscreen Respawn Banner & Promoted Shopping Brief
    expect(html).toContain('data-testid="grayscreen-respawn-banner"');
    expect(html).toContain('灰屏买装 · 复活 24s');
    expect(html).toContain('data-testid="grayscreen-shopping-brief"');

    // Opening Fountain Starter Builds & Recommended Boots
    expect(html).toContain('data-testid="fountain-starter-boots"');
    expect(html).toContain('海斗出门装');
    expect(html).toContain('守护者法球');
    expect(html).toContain('本命鞋');
    expect(html).toContain('法师之靴');

    // Augment Icon & Chinese Numerical Description (on tracks tab)
    expect(html).toContain('https://game.gtimg.cn/images/lol/act/img/augment/1029.png');
    const tracksHtml = renderToStaticMarkup(
      <TacticsDrawer
        projection={richProjection}
        catalog={catalog}
        collapsed={false}
        defaultTab="tracks"
        onToggleCollapse={vi.fn()}
        onTogglePin={vi.fn()}
        onSelectHero={vi.fn()}
        onSetBand={vi.fn()}
        onSelectTrack={vi.fn()}
        onLockAugment={vi.fn()}
        onRemoveAugment={vi.fn()}
        compactOverlay
      />,
    );
    expect(tracksHtml).toContain('技能命中触发100%攻击特效，冷却0.5秒。');

    // Champ Select 60s Bench Radar
    expect(html).toContain('data-testid="champ-select-bench-radar"');
    expect(html).toContain('选人备战席胜率雷达');
    expect(html).toContain('42s');
    expect(html).toContain('建议立即换取布兰德（Mayhem 胜率 +5.6%）');
    expect(html).toContain('布兰德');
    expect(html).toContain('56.8%');
    expect(html).toContain('+5.6%');

    fb.dispose();
  });

  it('auto-switches TacticsDrawer tabs across S1-S6 offers and grayscreen death, and formats integer gold + "+ 补录" picker', () => {
    // 1. Multi-stage S1..S6 offer auto-switching: 0 -> >0 => tracks, >0 -> 0 => items
    let tab: DrawerTab = 'items';
    for (const stage of [1, 2, 3, 4, 5, 6]) {
      tab = resolveDrawerAutoTab(0, 3, false, false, tab);
      expect(tab, `stage S${stage} offer start`).toBe('tracks');
      tab = resolveDrawerAutoTab(3, 0, false, false, tab);
      expect(tab, `stage S${stage} offer locked`).toBe('items');
    }
    // Death during tracks tab switches back to items
    tab = resolveDrawerAutoTab(0, 3, false, false, 'items');
    expect(tab).toBe('tracks');
    tab = resolveDrawerAutoTab(3, 3, false, true, tab);
    expect(tab).toBe('items');

    // 2. Integer gold (no decimals) + S1-S6 stage pills + '+ 补录' button
    const fb = createBrowserFallback();
    const base = fb.getSession();
    const catalog = fb.getCatalog();
    const proj: SessionProjection = {
      ...base,
      state: {
        ...base.state,
        stage: 6,
        board: {
          ...base.state.board,
          currentGold: 1427.89,
          gameTimeSeconds: 120,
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
      />,
    );
    expect(itemsHtml).toContain('1427G');
    expect(itemsHtml).not.toContain('1427.89');
    expect(itemsHtml).toContain('补录海克斯');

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
      />,
    );
    expect(tracksHtml).toContain('S5');
    expect(tracksHtml).toContain('S6');
    expect(tracksHtml).toContain('data-testid="drawer-add-augment-btn"');

    fb.dispose();
  });

  it('renders minimalist frosted ConsoleWorkspace across Idle, Live Match, and ChampSelect Radar without debug walls', () => {
    const fb = createBrowserFallback();
    const base = fb.getSession();
    const catalog = fb.getCatalog();

    // Idle mode
    const idleProj: SessionProjection = {
      ...base,
      state: { ...base.state, hasLiveMatch: false },
      champSelect: { ...base.champSelect!, active: false },
    };
    const idleHtml = renderToStaticMarkup(
      <ConsoleWorkspace projection={idleProj} catalog={catalog} onDispatch={vi.fn()} />,
    );
    expect(idleHtml).toContain('data-testid="console-idle-lookup"');
    expect(idleHtml).toContain('选人大厅');
    expect(idleHtml).toContain('局内同步');
    expect(idleHtml).toContain('识牌引擎');
    expect(idleHtml).not.toContain('2999 unreachable');
    expect(idleHtml).not.toContain('16:9 Lab');

    // Live Match mode
    const liveProj: SessionProjection = {
      ...base,
      state: { ...base.state, hasLiveMatch: true, stage: 5 },
      champSelect: { ...base.champSelect!, active: false },
    };
    const liveHtml = renderToStaticMarkup(
      <ConsoleWorkspace projection={liveProj} catalog={catalog} onDispatch={vi.fn()} />,
    );
    expect(liveHtml).toContain('data-testid="console-live-dashboard"');
    expect(liveHtml).toContain('已持有海克斯 (S1-S6');
    expect(liveHtml).toContain('补录海克斯');

    // Champ Select Radar mode
    const csProj: SessionProjection = {
      ...base,
      state: { ...base.state, hasLiveMatch: false },
      champSelect: {
        active: true,
        phase: 'FINALIZATION',
        timeLeftSec: 38,
        currentHero: {
          heroId: 'hero-1',
          name: '伊泽瑞尔',
          title: '探险家',
          iconUrl: '/champions/Ezreal.png',
          winRate: 0.51,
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
            iconUrl: '/champions/Brand.png',
            winRate: 0.572,
            pickRate: 0.06,
            tier: 1,
            isCurrentPick: false,
            deltaVsCurrent: 0.062,
          },
        ],
        bestSwapHeroId: 'hero-2',
        swapAdvice: '建议立即换取布兰德（Mayhem 胜率 +6.2%）',
      },
    };
    const csHtml = renderToStaticMarkup(
      <ConsoleWorkspace projection={csProj} catalog={catalog} onDispatch={vi.fn()} />,
    );
    expect(csHtml).toContain('data-testid="console-champ-select-radar"');
    expect(csHtml).toContain('选人备战席胜率雷达');
    expect(csHtml).toContain('38s');
    expect(csHtml).toContain('布兰德');

    fb.dispose();
  });
});
