import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  autoLockAugment,
  computeShoppingPlan,
  evaluateTactics,
  lockAugment,
  processCardOffer,
} from '../tacticsEngine';
import type { MatchState, StatsDb } from '../../types/domain';

function loadRealStatsDb(): StatsDb {
  const root = path.resolve(__dirname, '../../../data');
  const readJson = <T>(rel: string): T =>
    JSON.parse(fs.readFileSync(path.join(root, rel), 'utf-8')) as T;

  const itemMetadata = readJson<StatsDb['itemMetadata']>('aramhex/item_metadata.json');
  const mayhemChampions = readJson<StatsDb['mayhemChampions']>('opgg/mayhem_champions.json');
  const mergedItemMetadata: StatsDb['itemMetadata'] = { ...itemMetadata };
  for (const [id, name] of Object.entries(mayhemChampions.extra_items_zh ?? {})) {
    if (!mergedItemMetadata[id]) {
      mergedItemMetadata[id] = { name, total: 0, category: 'extra_mayhem', icon: '' };
    }
  }

  return {
    meta: readJson('aramhex/meta.json'),
    heroesAll: readJson('aramhex/heroes.json'),
    heroesTop: readJson('aramhex/bands/top/heroes.json'),
    augments: readJson('aramhex/augments.json'),
    itemMetadata: mergedItemMetadata,
    itemRecipes: readJson('aramhex/item_recipes.json'),
    coreBuilds: readJson('aramhex/core_builds.json'),
    heroAugmentsAll: readJson('aramhex/hero_augments.json'),
    heroAugmentsTop: readJson('aramhex/bands/top/hero_augments.json'),
    heroItems: readJson('aramhex/hero_item_recommendations.json'),
    heroAugmentItems: readJson('aramhex/hero_augment_items.json'),
    compTracks: readJson('comp_tracks.json'),
    mayhemChampions,
  };
}

const db = loadRealStatsDb();

function makeState(overrides: Partial<MatchState> = {}): MatchState {
  return {
    heroId: '96', // 大嘴 克格莫
    band: 'all',
    stage: 1,
    ownedAugments: [],
    offeredAugments: [],
    lastOfferMs: null,
    rerollCountInStage: 0,
    board: {
      heroId: '96',
      isDead: false,
      currentGold: 1800,
      gameTimeSeconds: 300,
      ownedItemIds: [],
      allyHasAntiHeal: true,
      enemies: [],
    },
    ...overrides,
  };
}

describe('TacticsEngine deterministic suite (real 15.66M CN dataset + 26 CompTracks)', () => {
  it('1. Pivot lock: 1029 虚幻武器 locks 虚幻特效机关枪流 and overrides core items', () => {
    const state = lockAugment(makeState({ heroId: '96' }), '1029');
    const plan = evaluateTactics(state, db);
    expect(plan.lockedTrack?.id).toBe('ethereal_on_hit');
    expect(plan.lockedTrack?.name).toBe('虚幻特效机关枪流');
    expect(plan.coreItemIds).toEqual(['3153', '3124', '3115']);
  });

  it('2. Bidirectional anti-trap: 1004 回归基本功 blocks 6696 公理圆弧, 3118 残疫 & 1349 终极唤醒', () => {
    // Owning 1004 blocks 1349 & 1088 in offer, and blocks 6696 & 3118 items
    const s1 = makeState({
      heroId: '42', // 飞机 库奇
      ownedAugments: ['1004'],
      offeredAugments: ['1349', '1088', '1058'],
    });
    const plan1 = evaluateTactics(s1, db);
    expect(plan1.blockedItemIds).toContain('6696');
    expect(plan1.blockedItemIds).toContain('3118');
    const card1349 = plan1.evaluatedCards.find((c) => c.augmentId === '1349');
    const card1088 = plan1.evaluatedCards.find((c) => c.augmentId === '1088');
    expect(card1349?.tagType).toBe('trap');
    expect(card1088?.tagType).toBe('trap');

    // Reverse direction: owning 1349 blocks 1004
    const s2 = makeState({
      heroId: '42',
      ownedAugments: ['1349'],
      offeredAugments: ['1004', '1058'],
    });
    const plan2 = evaluateTactics(s2, db);
    const card1004 = plan2.evaluatedCards.find((c) => c.augmentId === '1004');
    expect(card1004?.tagType).toBe('trap');
  });

  it('3. 25s Reroll Guard: t=1000ms -> t=12000ms stays Stage 1; t=40000ms advances to Stage 2', () => {
    let state = makeState({ stage: 1, lastOfferMs: null });
    state = processCardOffer(state, ['1029', '1045', '1058'], 1_000);
    expect(state.stage).toBe(1);
    expect(state.rerollCountInStage).toBe(0);

    // Reroll 11s later (<= 25s) -> stays Stage 1
    state = processCardOffer(state, ['1004', '1015', '1134'], 12_000);
    expect(state.stage).toBe(1);
    expect(state.rerollCountInStage).toBe(1);

    // Next offer 28s later (> 25s) -> advances to Stage 2
    state = processCardOffer(state, ['1048', '1156', '3086'], 40_000);
    expect(state.stage).toBe(2);
    expect(state.rerollCountInStage).toBe(0);
  });

  it('4. Inventory-Deducted GrayscreenBrief: Target 3153 破败, owns 1043 反曲之弓, gold=1800 -> buys 1053+1037, never a 2nd 1043', () => {
    const plan = computeShoppingPlan(
      ['3153', '3124', '3115'],
      ['1043'],
      1800,
      db.itemMetadata,
      db.itemRecipes,
    );
    expect(plan.targetItemId).toBe('3153');
    expect(plan.deductedOwnedComponents.map((c) => c.id)).toEqual(['1043']);
    expect(plan.remainingGoldToFinish).toBe(2500);
    expect(plan.canCompleteNow).toBe(false);
    const buyIds = plan.recommendedBuys.map((c) => c.id);
    expect(buyIds).toContain('1053'); // 吸血鬼节杖 900g
    expect(buyIds).toContain('1037'); // 十字镐 875g
    expect(buyIds).not.toContain('1043'); // NEVER recommends a second 反曲之弓
    expect(plan.goldLeftAfterBuys).toBe(25);
  });

  it('5. Enemy double-Heartsteel (3084 x2) + fed Aatrox with no ally anti-heal triggers both CounterAlerts', () => {
    const state = makeState({
      heroId: '96',
      ownedAugments: ['1029'],
      board: {
        heroId: '96',
        isDead: true,
        currentGold: 1650,
        gameTimeSeconds: 500,
        ownedItemIds: [],
        allyHasAntiHeal: false,
        enemies: [
          { championName: 'Aatrox', kills: 7, items: ['3084'] },
          { championName: 'DrMundo', kills: 4, items: ['3084'] },
        ],
      },
    });
    const plan = evaluateTactics(state, db);
    const alertIds = plan.counterAlerts.map((a) => a.id);
    expect(alertIds).toContain('anti_heartsteel_stack');
    expect(alertIds).toContain('anti_heal_urgent');
    const antiHeal = plan.counterAlerts.find((a) => a.id === 'anti_heal_urgent');
    expect(antiHeal?.recommendedItemIds).toContain('3123'); // AD 死刑宣告
  });

  it('6. Reroll EV signal fires when all 3 offered cards are weak (delta < -0.8%) and none is pivot/synergy', () => {
    // Pick 3 non-pivot augments with clearly negative winrate delta for Annie (heroId "1")
    const heroBase = db.heroesAll['1'].win_rate;
    const pivotSet = new Set(db.compTracks.tracks.flatMap((t) => t.pivot_augment_ids));
    const weakAugs = Object.entries(db.heroAugmentsAll['1'])
      .filter(([id, s]) => !pivotSet.has(id) && s.games >= 3000 && s.win_rate - heroBase < -0.02)
      .slice(0, 3)
      .map(([id]) => id);
    expect(weakAugs.length).toBe(3);

    const state = makeState({
      heroId: '1',
      offeredAugments: weakAugs,
    });
    const plan = evaluateTactics(state, db);
    expect(plan.shouldReroll).toBe(true);
    expect(plan.rerollAdvice).toContain('摇骰子');
  });

  it('7. Universal 173-hero Layer 1 ordered build fallback + all vs top band switch', () => {
    const planAll = evaluateTactics(makeState({ heroId: '1', band: 'all' }), db);
    const planTop = evaluateTactics(makeState({ heroId: '1', band: 'top' }), db);
    expect(planAll.coreItemIds.length).toBe(3);
    expect(planAll.heroName).toBe('安妮');
    expect(planAll.heroBaseWinRate).toBeCloseTo(db.heroesAll['1'].win_rate, 4);
    expect(planTop.heroBaseWinRate).toBeCloseTo(db.heroesTop['1'].win_rate, 4);
    expect(planAll.heroBaseWinRate).not.toBe(planTop.heroBaseWinRate);
  });

  it('8. Pure aram-mayhem OP.GG dataset: 173/173 heroes, zero regular aram contamination, surfaces KogMaw (96) profile', () => {
    expect(db.mayhemChampions.meta.mode).toBe('aram-mayhem');
    expect(db.mayhemChampions.meta.source).toContain('aram-mayhem');
    const cnHeroIds = Object.keys(db.heroesAll);
    const mayhemHeroIds = Object.keys(db.mayhemChampions.champions);
    expect(cnHeroIds.length).toBe(173);
    expect(mayhemHeroIds.length).toBe(173);
    for (const id of cnHeroIds) {
      expect(db.mayhemChampions.champions[id]).toBeDefined();
    }

    const plan = evaluateTactics(makeState({ heroId: '96' }), db);
    expect(plan.mayhemProfile).not.toBeNull();
    expect(plan.mayhemProfile?.mayhemTier).toBe(3);
    expect(plan.mayhemProfile?.mayhemRank).toBe(125);
    expect(plan.mayhemProfile?.skillOrder).toBe('W > Q > E');
    expect(plan.mayhemProfile?.summonerSpells).toEqual(['闪现', '幽灵疾步']);
    expect(plan.mayhemProfile?.starterBuilds[0]).toEqual(['短剑', '狂战士胫甲']);
    expect(plan.mayhemProfile?.recommendedBoots).toContain('狂战士胫甲');
  });

  it('9. Graceful skillOrder fallback for Viktor (112) + dual-server OP.GG Mayhem endorsement badge', () => {
    const viktorPlan = evaluateTactics(makeState({ heroId: '112' }), db);
    expect(viktorPlan.mayhemProfile?.skillOrder).toBe('以流派/英雄主技能为准');

    const kogPlan = evaluateTactics(
      makeState({
        heroId: '96',
        offeredAugments: ['3086', '3081', '1058'],
      }),
      db,
    );
    const beeCard = kogPlan.evaluatedCards.find((c) => c.augmentId === '3086');
    const fateCard = kogPlan.evaluatedCards.find((c) => c.augmentId === '3081');
    expect(beeCard?.opggMayhemEndorsed).toBe(true);
    expect(fateCard?.opggMayhemEndorsed).toBe(true);
  });

  it('10. Hands-free vision auto-lock locks immediately and rolls back cleanly if a 25s reroll follows', () => {
    let state = processCardOffer(makeState({ heroId: '96' }), ['1029', '1045', '1037'], 1_000);
    // Vision auto-locks 1029 when modal disappears
    state = autoLockAugment(state, '1029');
    expect(state.ownedAugments).toEqual(['1029']);
    expect(state.provisionalAutoLockId).toBe('1029');

    // If a new offer appears 1.2s later (player actually clicked Reroll dice!), 1029 rolls back!
    state = processCardOffer(state, ['1134', '3086', '1058'], 2_200);
    expect(state.stage).toBe(1);
    expect(state.ownedAugments).toEqual([]);
    expect(state.provisionalAutoLockId).toBeNull();

    // Now player clicks 3086 in-game -> vision auto-locks 3086 -> 40s later Stage 2 offer arrives -> 3086 stays permanently!
    state = autoLockAugment(state, '3086');
    expect(state.ownedAugments).toEqual(['3086']);
    state = processCardOffer(state, ['1045', '1129', '1068'], 45_000);
    expect(state.stage).toBe(2);
    expect(state.ownedAugments).toEqual(['3086']);
  });
});
