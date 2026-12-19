import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { createBrowserFallback } from '../bridge/browserFallback';
import { CardsHud } from '../components/CardsHud';
import { TacticsDrawer } from '../components/TacticsDrawer';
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
    expect(html).toContain('灰屏买装窗 · 复活 24s（复活后自动隐身）');
    expect(html).toContain('data-testid="grayscreen-shopping-brief"');
    expect(html).toContain('当前阵亡立刻补件');

    // Opening Fountain Starter Builds & Recommended Boots
    expect(html).toContain('data-testid="fountain-starter-boots"');
    expect(html).toContain('海斗出门装');
    expect(html).toContain('守护者法球');
    expect(html).toContain('本命鞋');
    expect(html).toContain('法师之靴');

    // Augment Icon & Chinese Numerical Description
    expect(html).toContain('https://game.gtimg.cn/images/lol/act/img/augment/1029.png');
    expect(html).toContain('技能命中触发100%攻击特效，冷却0.5秒。');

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
});
