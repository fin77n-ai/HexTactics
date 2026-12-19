import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { CatalogSnapshot, SessionProjection, TacticalPlanView } from '../../types/session';
import { CardsHud } from '../CardsHud';
import { TacticsDrawer } from '../TacticsDrawer';

function makePlan(): TacticalPlanView {
  return {
    heroId: 'syndra',
    heroName: '暗黑元首',
    heroTitle: '辛德拉',
    heroIconUrl: '',
    heroBaseWinRate: 0.532,
    damageProfile: 'AP',
    activeTrack: {
      id: 'haste-mage',
      name: '技能急速流',
      archetypeHint: '高频技能压制',
      skillPriorityNote: '主Q副E',
      isManuallySelected: false,
      affinityScore: 92,
      liveReason: '尤里卡将高法强转为极速冷却',
      coreItemPreviews: [
        { id: '3089', name: '灭世者的死亡之帽', iconUrl: '', gold: 3600 },
        { id: '6655', name: '卢登的伙伴', iconUrl: '', gold: 2850 },
        { id: '4645', name: '影焰', iconUrl: '', gold: 3200 },
      ],
      targetAugments: [
        { id: 'eureka', name: '尤里卡', rarity: 'prismatic', desc: '法强转化为技能急速' },
      ],
    },
    recommendedTracks: [
      {
        id: 'haste-mage',
        name: '技能急速流',
        archetypeHint: '高频技能压制',
        skillPriorityNote: '主Q副E',
        isManuallySelected: false,
        affinityScore: 92,
        liveReason: '尤里卡将高法强转为极速冷却',
        coreItemPreviews: [
          { id: '3089', name: '灭世者的死亡之帽', iconUrl: '', gold: 3600 },
          { id: '6655', name: '卢登的伙伴', iconUrl: '', gold: 2850 },
          { id: '4645', name: '影焰', iconUrl: '', gold: 3200 },
        ],
        targetAugments: [
          { id: 'eureka', name: '尤里卡', rarity: 'prismatic', desc: '法强转化为技能急速' },
        ],
      },
      {
        id: 'burst-ap',
        name: '法穿秒杀流',
        archetypeHint: '一套蒸发脆皮',
        skillPriorityNote: '主Q副W',
        isManuallySelected: false,
        affinityScore: 84,
        liveReason: '高法穿秒杀后排',
        coreItemPreviews: [
          { id: '3135', name: '虚空之杖', iconUrl: '', gold: 3000 },
          { id: '4645', name: '影焰', iconUrl: '', gold: 3200 },
          { id: '3157', name: '中娅沙漏', iconUrl: '', gold: 3250 },
        ],
        targetAugments: [],
      },
    ],
    scoredCards: [
      {
        slotIndex: 0,
        augmentId: 'eureka',
        name: '尤里卡',
        rarity: 'prismatic',
        score: 96,
        winRate: 0.582,
        deltaWinRate: 0.05,
        games: 4200,
        lowSample: false,
        opggEndorsed: true,
        opggTier: 0,
        tag: 'best_pivot',
        badge: '核心',
        rationale: '高法强转急速，技能循环拉满',
      },
      {
        slotIndex: 2,
        augmentId: 'jewel',
        name: '珠光护手',
        rarity: 'prismatic',
        score: 88,
        winRate: 0.548,
        deltaWinRate: 0.016,
        games: 3100,
        lowSample: false,
        opggEndorsed: false,
        opggTier: 1,
        tag: 'synergy',
        badge: '联动',
        rationale: '技能可暴击，收割爆发高',
      },
    ],
    shouldReroll: false,
    rerollReason: '',
    skillOrder: 'Q>E>W',
    skillPriorityNote: '主Q副E',
    coreItems: [
      { id: '3089', name: '灭世者的死亡之帽', iconUrl: '', gold: 3600 },
      { id: '6655', name: '卢登的伙伴', iconUrl: '', gold: 2850 },
      { id: '4645', name: '影焰', iconUrl: '', gold: 3200 },
    ],
    coreBuildWinRate: 0.57,
    coreBuildPickRate: 0.24,
    coreBuildSource: 'aramhex',
    flexItems: [{ id: '3157', name: '中娅沙漏', iconUrl: '', gold: 3250 }],
    counterAlerts: [],
    heartsteelAdvice: {
      verdict: 'unknown',
      badge: '',
      enemyMeleeCount: null,
      source: 'none',
      reason: '',
      recommendedAltItem: null,
    },
    lateGameDecayWarning: null,
    shoppingPlan: {
      targetItem: { id: '3089', name: '灭世者的死亡之帽', iconUrl: '', gold: 3600 },
      urgentCounterItem: null,
      canCompleteNow: false,
      remainingGoldToFinish: 1200,
      deductedGold: 0,
      immediateBuys: [],
      rationale: '优先补大棒合成帽子',
    },
    buildPhaseLabel: '联动「尤里卡」× 技能急速流 · 高法强转急速',
    starterBuilds: [],
    recommendedBoots: [],
  };
}

function makeProjection(): SessionProjection {
  return {
    state: {
      heroId: 'syndra',
      band: 'top',
      stage: 1,
      ownedAugments: [{ id: 'eureka', name: '尤里卡', rarity: 'prismatic' }],
      offeredAugments: ['eureka', 'jewel'],
      selectedTrackId: null,
      board: {
        gameTimeSeconds: 180,
        currentGold: 2400,
        isDead: false,
        ownedItems: [],
        allyHasAntiHeal: false,
        enemies: [],
        enemyMeleeOverride: null,
      },
      hasLiveMatch: true,
    },
    plan: makePlan(),
    ui: {
      showHud: true,
      showDrawer: true,
      drawerPinned: false,
      drawerOffsetX: 0,
      drawerOffsetY: 0,
      overlayInteractive: true,
      coachTip: null,
    },
    sensors: {
      mode: 'live',
      visionStatus: 'ok',
      visionDetail: 'ready',
      liveClientStatus: 'ok',
      liveClientDetail: 'connected',
    },
  };
}

const emptyCatalog: CatalogSnapshot = {
  patch: '15.1',
  heroes: [],
  augments: [
    { id: 'eureka', name: '尤里卡', rarity: 'prismatic' },
    { id: 'jewel', name: '珠光护手', rarity: 'prismatic' },
  ],
  items: [],
  tracks: [],
  presets: [],
};

describe('CardsHud 2-of-3 physical slot alignment', () => {
  it('renders a fixed 3-column grid aligned by slotIndex without collapsing to grid-cols-2', () => {
    const html = renderToStaticMarkup(
      <CardsHud
        plan={makePlan()}
        overlayInteractive
        compactOverlay
        onLockCard={vi.fn()}
      />,
    );

    expect(html).toContain('data-testid="cards-hud-compact-grid" class="grid gap-2 grid-cols-3"');
    expect(html).not.toContain('grid-cols-2');
    expect(html).toContain('data-testid="cards-hud-slot-0"');
    expect(html).toContain('尤里卡');
    expect(html).toContain('data-testid="cards-hud-slot-placeholder-1"');
    expect(html).toContain('扫描中 · 移开鼠标补齐');
    expect(html).toContain('data-testid="cards-hud-slot-2"');
    expect(html).toContain('珠光护手');
  });
});

describe('TacticsDrawer synergy visibility & track core items', () => {
  it('shows honest baseline state before picking augments (ownedAugments = [])', () => {
    const baselineProjection = makeProjection();
    baselineProjection.state.ownedAugments = [];

    const html = renderToStaticMarkup(
      <TacticsDrawer
        projection={baselineProjection}
        catalog={emptyCatalog}
        defaultTab="items"
        onSelectHero={vi.fn()}
        onSetBand={vi.fn()}
        onSelectTrack={vi.fn()}
        onLockAugment={vi.fn()}
        onRemoveAugment={vi.fn()}
      />,
    );

    expect(html).toContain('data-testid="synergy-driver-banner"');
    expect(html).toContain('data-testid="synergy-baseline-badge"');
    expect(html).toContain('待选海克斯 · 基础推荐出装（选牌后自动根据海克斯变阵）');
    expect(html).not.toContain('已随海克斯实时变阵');
    expect(html).not.toContain('⚡海克斯联动');
  });

  it('renders active synergy driver banner, removable pill, and core item boost after picking augment', () => {
    const activeProjection = makeProjection();
    activeProjection.state.ownedAugments = [
      { id: '1030', name: '尤里卡', rarity: 'prismatic' },
    ];

    const html = renderToStaticMarkup(
      <TacticsDrawer
        projection={activeProjection}
        catalog={emptyCatalog}
        defaultTab="items"
        onSelectHero={vi.fn()}
        onSetBand={vi.fn()}
        onSelectTrack={vi.fn()}
        onLockAugment={vi.fn()}
        onRemoveAugment={vi.fn()}
      />,
    );

    expect(html).toContain('data-testid="synergy-driver-banner"');
    expect(html).toContain('data-testid="synergy-active-badge"');
    expect(html).toContain('⚡ 已随海克斯实时变阵');
    expect(html).toContain('流派：技能急速流');
    expect(html).toContain('已拿：尤里卡');
    expect(html).toContain('aria-label="移除 尤里卡"');
    expect(html).toContain('联动「尤里卡」× 技能急速流 · 高法强转急速');
    expect(html).toContain('data-testid="core-item-synergy-tag"');
    expect(html).toContain('⚡海克斯联动');
  });

  it('renders track core items strip and quick-pick bar in 海克斯流派 tab', () => {
    const html = renderToStaticMarkup(
      <TacticsDrawer
        projection={makeProjection()}
        catalog={emptyCatalog}
        defaultTab="tracks"
        onSelectHero={vi.fn()}
        onSetBand={vi.fn()}
        onSelectTrack={vi.fn()}
        onLockAugment={vi.fn()}
        onRemoveAugment={vi.fn()}
      />,
    );

    expect(html).toContain('data-testid="tracks-quick-pick-bar"');
    expect(html).toContain('本轮候选 · 点击秒锁（立即锁入并重算出装）');
    expect(html).toContain('data-testid="track-core-items-haste-mage"');
    expect(html).toContain('流派核心出装');
    expect(html).toContain('灭世者的死亡之帽');
    expect(html).toContain('卢登的伙伴');
    expect(html).toContain('影焰');
    expect(html).toContain('data-testid="track-core-items-burst-ap"');
    expect(html).toContain('虚空之杖');
  });
});
