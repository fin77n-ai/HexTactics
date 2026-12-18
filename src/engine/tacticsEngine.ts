import type {
  CompTrack,
  CounterAlert,
  DamageProfile,
  EvaluatedCard,
  MatchState,
  MayhemHeroProfile,
  RecipeComponent,
  ShoppingPlan,
  StatsDb,
  TacticalPlan,
} from '../types/domain';

export const REROLL_GUARD_WINDOW_MS = 25_000;
const BAYESIAN_PRIOR_GAMES = 1500;
const FED_HEALER_NAMES = new Set([
  'aatrox', '剑魔', '暗裔剑魔',
  'soraka', '索拉卡', '众星之子',
  'drmundo', 'mundo', '蒙多', '祖安狂人',
  'briar', '贝蕾亚', '狂厄蔷薇',
  'swain', '斯维因', '诺克萨斯统领',
  'vladimir', '弗拉基米尔', '猩红收割者',
  'warwick', '沃里克', '祖安怒兽',
  'sylas', '塞拉斯', '解脱者',
  'yuumi', '悠米', '魔法猫咪',
]);

/**
 * 25-second Reroll Guard:
 * If a new OfferFrame arrives within 25s of the previous offer, treat it as a dice reroll
 * inside the SAME augment stage rather than advancing stage 1 -> 2 -> 3.
 */
export function processCardOffer(
  prevState: MatchState,
  offeredIds: string[],
  nowMs: number,
): MatchState {
  const isReroll =
    prevState.lastOfferMs !== null &&
    nowMs - prevState.lastOfferMs <= REROLL_GUARD_WINDOW_MS;

  // If vision provisionally auto-locked a card when the modal briefly flashed during a reroll,
  // roll it back automatically so rerolling never pollutes OwnedAugments!
  const rolledBackOwned =
    isReroll && prevState.provisionalAutoLockId
      ? prevState.ownedAugments.filter((id) => id !== prevState.provisionalAutoLockId)
      : prevState.ownedAugments;

  const nextStage: 1 | 2 | 3 = isReroll
    ? prevState.stage
    : prevState.lastOfferMs === null
      ? prevState.stage
      : (Math.min(3, prevState.stage + 1) as 1 | 2 | 3);

  return {
    ...prevState,
    stage: nextStage,
    ownedAugments: rolledBackOwned,
    offeredAugments: offeredIds,
    lastOfferMs: nowMs,
    rerollCountInStage: isReroll ? prevState.rerollCountInStage + 1 : 0,
    provisionalAutoLockId: null,
  };
}

/**
 * Lock a chosen augment into OwnedAugments (manual click/hotkey: permanent).
 */
export function lockAugment(prevState: MatchState, augmentId: string): MatchState {
  const owned = prevState.ownedAugments.includes(augmentId)
    ? prevState.ownedAugments
    : [...prevState.ownedAugments, augmentId];
  return {
    ...prevState,
    ownedAugments: owned,
    offeredAugments: [],
    provisionalAutoLockId: null,
  };
}

/**
 * Hands-free vision auto-lock when player clicks a card directly in-game:
 * Locks immediately for instant drawer update, and marks `provisionalAutoLockId`
 * so a 25s Reroll flash can roll it back cleanly if the click was on a Reroll dice.
 */
export function autoLockAugment(prevState: MatchState, augmentId: string): MatchState {
  const alreadyOwned = prevState.ownedAugments.includes(augmentId);
  const owned = alreadyOwned
    ? prevState.ownedAugments
    : [...prevState.ownedAugments, augmentId];
  return {
    ...prevState,
    ownedAugments: owned,
    offeredAugments: [],
    provisionalAutoLockId: alreadyOwned ? null : augmentId,
  };
}

export function inferDamageProfile(
  coreItemIds: string[],
  itemMetadata: StatsDb['itemMetadata'],
): DamageProfile {
  let ap = 0;
  let ad = 0;
  let tank = 0;
  for (const id of coreItemIds) {
    const types = itemMetadata[id]?.types ?? [];
    if (types.includes('SpellDamage') || types.includes('MagicPenetration')) ap += 2;
    if (types.includes('Damage') || types.includes('AttackSpeed') || types.includes('CriticalStrike')) ad += 2;
    if (types.includes('Health') || types.includes('Armor') || types.includes('SpellBlock')) tank += 1;
  }
  if (ap > ad && ap >= tank) return 'ap';
  if (ad >= ap && ad >= tank) return 'ad';
  return 'tank';
}

/**
 * Detect whether `candidateId` conflicts with any `ownedAugments` via CompTracks
 * (bidirectional: owning pivot blocks anti_trap, AND owning anti_trap blocks pivot).
 */
function findConflictTrack(
  candidateId: string,
  ownedAugments: string[],
  tracks: CompTrack[],
): CompTrack | null {
  for (const track of tracks) {
    const ownsPivot = track.pivot_augment_ids.some((id) => ownedAugments.includes(id));
    if (ownsPivot && track.anti_trap_augment_ids.includes(candidateId)) {
      return track;
    }
    const ownsTrap = track.anti_trap_augment_ids.some((id) => ownedAugments.includes(id));
    if (ownsTrap && track.pivot_augment_ids.includes(candidateId)) {
      return track;
    }
  }
  return null;
}

/**
 * Inventory-Deducted GrayscreenBrief Component Solver:
 * 1. Skips completed core items already in `ownedItemIds`.
 * 2. Recursively deducts owned components one-for-one (multiset subtraction).
 * 3. Computes exact remaining gold to finish target item & greedily picks best affordable components.
 */
export function computeShoppingPlan(
  targetCoreItemIds: string[],
  ownedItemIds: string[],
  currentGold: number,
  itemMetadata: StatsDb['itemMetadata'],
  itemRecipes: StatsDb['itemRecipes'],
  tearFamilyIds: string[] = ['3070', '3004', '3040', '3003', '3119'],
): ShoppingPlan {
  const ownedBag = [...ownedItemIds];
  const takeFromBag = (id: string): boolean => {
    const idx = ownedBag.indexOf(id);
    if (idx >= 0) {
      ownedBag.splice(idx, 1);
      return true;
    }
    return false;
  };

  // Tear early-buy check (400g) if target build contains a Tear item and player owns none
  const buildNeedsTear = targetCoreItemIds.some((id) => tearFamilyIds.includes(id));
  const playerHasTear = ownedItemIds.some((id) => tearFamilyIds.includes(id));
  const tearEarlyBuyRecommended = buildNeedsTear && !playerHasTear && currentGold >= 400;

  // Find first unfinished core item
  const targetItemId = targetCoreItemIds.find((id) => !ownedItemIds.includes(id)) ?? null;
  if (!targetItemId) {
    return {
      targetItemId: null,
      targetItemName: '核心三件套已成型',
      targetItemTotal: 0,
      remainingGoldToFinish: 0,
      canCompleteNow: false,
      deductedOwnedComponents: [],
      recommendedBuys: [],
      tearEarlyBuyRecommended,
      goldLeftAfterBuys: currentGold,
    };
  }

  const targetMeta = itemMetadata[targetItemId];
  const targetRecipe = itemRecipes[targetItemId];
  const targetItemTotal = targetRecipe?.total ?? targetMeta?.total ?? 3000;
  const targetItemName = targetRecipe?.name ?? targetMeta?.name ?? targetItemId;

  const deductedOwnedComponents: RecipeComponent[] = [];
  const missingComponents: RecipeComponent[] = [];

  const collectMissing = (itemId: string) => {
    const recipe = itemRecipes[itemId];
    const comps = recipe?.components ?? [];
    for (const comp of comps) {
      if (takeFromBag(comp.id)) {
        deductedOwnedComponents.push(comp);
      } else {
        missingComponents.push(comp);
      }
    }
  };

  collectMissing(targetItemId);

  const deductedGold = deductedOwnedComponents.reduce((sum, c) => sum + c.total, 0);
  const remainingGoldToFinish = Math.max(0, targetItemTotal - deductedGold);
  const canCompleteNow = currentGold >= remainingGoldToFinish;

  if (canCompleteNow) {
    return {
      targetItemId,
      targetItemName,
      targetItemTotal,
      remainingGoldToFinish,
      canCompleteNow: true,
      deductedOwnedComponents,
      recommendedBuys: [{ id: targetItemId, name: `${targetItemName} (直接合成)`, total: remainingGoldToFinish }],
      tearEarlyBuyRecommended: false,
      goldLeftAfterBuys: currentGold - remainingGoldToFinish,
    };
  }

  // Greedy pick highest-value affordable missing components
  let goldLeft = currentGold;
  const recommendedBuys: RecipeComponent[] = [];

  if (tearEarlyBuyRecommended && !missingComponents.some((c) => c.id === '3070')) {
    recommendedBuys.push({ id: '3070', name: itemMetadata['3070']?.name ?? '女神之泪', total: 400 });
    goldLeft -= 400;
  }

  const sortedMissing = [...missingComponents].sort((a, b) => b.total - a.total);
  for (const comp of sortedMissing) {
    if (comp.total <= goldLeft) {
      recommendedBuys.push(comp);
      goldLeft -= comp.total;
    } else {
      // Try sub-components if this component itself has a recipe
      const subComps = itemRecipes[comp.id]?.components ?? [];
      const sortedSubs = [...subComps].sort((a, b) => b.total - a.total);
      for (const sub of sortedSubs) {
        if (takeFromBag(sub.id)) {
          deductedOwnedComponents.push(sub);
          continue;
        }
        if (sub.total <= goldLeft) {
          recommendedBuys.push(sub);
          goldLeft -= sub.total;
        }
      }
    }
  }

  return {
    targetItemId,
    targetItemName,
    targetItemTotal,
    remainingGoldToFinish,
    canCompleteNow: false,
    deductedOwnedComponents,
    recommendedBuys,
    tearEarlyBuyRecommended,
    goldLeftAfterBuys: goldLeft,
  };
}

/**
 * Pure deterministic TacticsEngine::evaluate
 */
export function evaluateTactics(state: MatchState, db: StatsDb): TacticalPlan {
  const heroesMap = state.band === 'top' ? db.heroesTop : db.heroesAll;
  const heroAugMap =
    (state.band === 'top' ? db.heroAugmentsTop[state.heroId] : db.heroAugmentsAll[state.heroId]) ??
    db.heroAugmentsAll[state.heroId] ??
    {};

  const heroStat = heroesMap[state.heroId] ?? db.heroesAll[state.heroId];
  const heroBaseWinRate = heroStat?.win_rate ?? 0.5;
  const lowSampleThreshold = db.meta.low_sample_threshold ?? 3000;
  const excludedAugIds = new Set(Object.keys(db.meta.excluded_augments ?? {}));

  // 1. Rank Top-3 data-backed CompTracks most compatible with this champion
  const tracks = db.compTracks.tracks;
  const heroRecItemsMap = db.heroItems[state.heroId] ?? {};
  const recommendedTracks = [...tracks]
    .map((t) => {
      let affinity = 0;
      for (const pid of t.pivot_augment_ids) {
        const s = heroAugMap[pid];
        if (s && s.games >= 300) {
          affinity += 2.0 + (s.win_rate - heroBaseWinRate) * 80;
        }
      }
      for (const sid of t.synergy_augment_ids) {
        const s = heroAugMap[sid];
        if (s && s.games >= 300) {
          affinity += 0.6 + Math.max(0, s.win_rate - heroBaseWinRate) * 40;
        }
      }
      for (const itemId of t.core_item_ids) {
        const is = heroRecItemsMap[itemId];
        if (is && is.games >= 300) {
          affinity += 1.4;
        }
      }
      return { track: t, affinity };
    })
    .sort((a, b) => b.affinity - a.affinity)
    .slice(0, 3)
    .map((x) => x.track);

  // Identify active CompTrack: explicit user selection (`selectedTrackId`) overrides auto-locked pivot track
  const selectedTrack = state.selectedTrackId
    ? tracks.find((t) => t.id === state.selectedTrackId) ?? null
    : null;
  const autoLockedTrack =
    tracks.find((t) => t.pivot_augment_ids.some((pid) => state.ownedAugments.includes(pid))) ?? null;
  const lockedTrack = selectedTrack ?? autoLockedTrack;

  // 2. Collect blocked items from lockedTrack
  const blockedItemIds = lockedTrack ? [...lockedTrack.anti_trap_item_ids] : [];
  const blockedItemSet = new Set(blockedItemIds);

  // 3. Layer 1 Core Build (ordered 1->2->3) + Layer 2 CompTrack override
  const heroCoreBuilds = db.coreBuilds[state.heroId] ?? [];
  const topOrderedBuild =
    heroCoreBuilds.find((b) => b.ordered && b.items.every((id) => !blockedItemSet.has(id))) ??
    heroCoreBuilds[0] ??
    null;

  const baseCoreItems = topOrderedBuild?.items ?? [];
  let coreItemIds = lockedTrack
    ? lockedTrack.core_item_ids.slice(0, 3)
    : baseCoreItems.slice(0, 3);

  // Apply hero_augment_items synergy boost when player owns augments (e.g. 3081 命运之武器)
  const augItemsForHero = db.heroAugmentItems[state.heroId] ?? {};
  const synergyItemBoosts: string[] = [];
  for (const ownedAugId of state.ownedAugments) {
    if (excludedAugIds.has(ownedAugId)) continue;
    const group = augItemsForHero[ownedAugId];
    if (!group?.items?.length) continue;
    for (const entry of group.items) {
      if (blockedItemSet.has(entry.item)) continue;
      const entryWr = entry.games > 0 ? entry.wins / entry.games : 0;
      const ctrlWr =
        entry.control && entry.control.games > 0
          ? entry.control.wins / entry.control.games
          : heroBaseWinRate;
      if (entryWr - ctrlWr >= 0.015 && !coreItemIds.includes(entry.item)) {
        synergyItemBoosts.push(entry.item);
      }
    }
  }

  // Flex items from hero_item_recommendations (complete_equipment, not in core, not blocked)
  const heroRecItems = db.heroItems[state.heroId] ?? {};
  const flexItemIds = [
    ...synergyItemBoosts,
    ...Object.entries(heroRecItems)
      .filter(([id, stat]) => {
        if (coreItemIds.includes(id) || blockedItemSet.has(id)) return false;
        const meta = db.itemMetadata[id];
        return meta?.category === 'complete_equipment' && stat.games >= 500;
      })
      .sort((a, b) => b[1].win_rate - a[1].win_rate)
      .map(([id]) => id),
  ].slice(0, 4);

  const damageProfile = inferDamageProfile(coreItemIds, db.itemMetadata);

  // Build pure OP.GG aram-mayhem hero profile
  const rawMayhem = db.mayhemChampions?.champions?.[state.heroId];
  const resolveItemName = (id: string): string =>
    db.itemMetadata[id]?.name ?? db.mayhemChampions?.extra_items_zh?.[id] ?? id;

  const mayhemProfile: MayhemHeroProfile | null = rawMayhem
    ? {
        mayhemTier: rawMayhem.tier,
        mayhemRank: rawMayhem.rank,
        skillOrder: rawMayhem.skill_order_str
          ? rawMayhem.skill_order_str
              .split('>')
              .map((s) => s.trim())
              .filter(Boolean)
              .join(' > ')
          : '以流派/英雄主技能为准',
        summonerSpells: (rawMayhem.summoner_spells ?? []).map((s) => s.name),
        starterBuilds: (rawMayhem.starter_builds ?? []).map((build) =>
          build.map((id) => resolveItemName(id)),
        ),
        recommendedBoots: (rawMayhem.boots ?? []).map((id) => resolveItemName(id)),
        opggTopAugmentIds: (rawMayhem.top_augments ?? []).map((a) => String(a.id)),
        opggTopAugmentNames: (rawMayhem.top_augments ?? []).map((a) => a.name),
      }
    : null;

  const opggTopAugIdSet = new Set(mayhemProfile?.opggTopAugmentIds ?? []);
  const opggTopAugNameSet = new Set(mayhemProfile?.opggTopAugmentNames ?? []);

  // 4. Evaluate offered cards
  const evaluatedCards: EvaluatedCard[] = state.offeredAugments.map((augId) => {
    const augMeta = db.augments[augId] ?? { name: `海克斯 #${augId}`, rarity: 'gold' as const };
    const stat = heroAugMap[augId];
    const games = stat?.games ?? 0;
    const winRate = stat ? stat.win_rate : null;
    const lowSample = games < lowSampleThreshold;
    const excluded = excludedAugIds.has(augId);

    const rawDelta = winRate !== null ? winRate - heroBaseWinRate : 0;
    const shrunkDelta =
      games > 0 ? (games / (games + BAYESIAN_PRIOR_GAMES)) * rawDelta : 0;

    let score = shrunkDelta * 100;
    let tagType: EvaluatedCard['tagType'] = 'neutral';
    let badge = '📊 常规过渡';
    let reason =
      winRate !== null
        ? `胜率 ${(winRate * 100).toFixed(1)}% (${rawDelta >= 0 ? '+' : ''}${(rawDelta * 100).toFixed(1)}%)`
        : '暂无该英雄样本，按流派机制评估';
    let matchedTrackId: string | undefined;
    let matchedTrackName: string | undefined;

    const conflictTrack =
      findConflictTrack(augId, state.ownedAugments, tracks) ??
      (lockedTrack && lockedTrack.anti_trap_augment_ids.includes(augId) ? lockedTrack : null);
    const pivotTrack = tracks.find((t) => t.pivot_augment_ids.includes(augId));
    const isPivotForSelected = lockedTrack?.pivot_augment_ids.includes(augId) ?? false;
    const isSynergyForLocked = lockedTrack?.synergy_augment_ids.includes(augId) ?? false;

    if (conflictTrack) {
      score -= 120;
      tagType = 'trap';
      badge = '⛔ 方案冲突警告';
      reason = `与「${conflictTrack.name}」硬性冲突，严禁拿取！`;
      matchedTrackId = conflictTrack.id;
      matchedTrackName = conflictTrack.name;
    } else if (isPivotForSelected && lockedTrack) {
      score += 5.5;
      tagType = 'pivot';
      badge = '★ 流派核心';
      reason = `「${lockedTrack.name}」核心启动卡 · ${lockedTrack.archetype_hint}`;
      matchedTrackId = lockedTrack.id;
      matchedTrackName = lockedTrack.name;
    } else if (isSynergyForLocked && lockedTrack) {
      score += 4.5;
      tagType = 'synergy';
      badge = '✨ 方案拼图';
      reason = `契合「${lockedTrack.name}」核心联动，产生乘算质变`;
      matchedTrackId = lockedTrack.id;
      matchedTrackName = lockedTrack.name;
    } else if (pivotTrack && (!lockedTrack || lockedTrack.id === pivotTrack.id)) {
      score += state.stage <= 2 ? 5.0 : 2.5;
      tagType = 'pivot';
      badge = '🔥 流派转职核';
      reason = `锁定「${pivotTrack.name}」：${pivotTrack.archetype_hint}`;
      matchedTrackId = pivotTrack.id;
      matchedTrackName = pivotTrack.name;
    } else if (rawDelta >= 0.015 && !lowSample) {
      tagType = 'stat_high';
      badge = '📊 英雄高胜率单卡';
      reason = `单卡胜率 ${(winRate! * 100).toFixed(1)}% (+${(rawDelta * 100).toFixed(1)}%)`;
    }

    if (excluded) {
      score -= 50;
      badge = '⚠️ 去偏排除卡';
    }

    const opggMayhemEndorsed =
      opggTopAugIdSet.has(augId) || opggTopAugNameSet.has(augMeta.name);

    return {
      augmentId: augId,
      name: augMeta.name,
      rarity: augMeta.rarity,
      score: Number(score.toFixed(2)),
      winRate,
      deltaVsHeroBase: rawDelta,
      games,
      lowSample,
      excluded,
      tagType,
      badge,
      reason,
      matchedTrackId,
      matchedTrackName,
      opggMayhemEndorsed,
    };
  });

  const sortedCards = [...evaluatedCards].sort((a, b) => b.score - a.score);
  const bestCard = sortedCards[0] ?? null;

  // 5. Reroll EV Signal: fire when none fits a CompTrack and all cards are below baseline (<= -0.5%) or trap
  const hasGoodTrackPiece = evaluatedCards.some(
    (c) => c.tagType === 'pivot' || c.tagType === 'synergy',
  );
  const allWeak =
    evaluatedCards.length > 0 &&
    !hasGoodTrackPiece &&
    evaluatedCards.every((c) => c.deltaVsHeroBase <= -0.005 || c.tagType === 'trap');

  const shouldReroll = allWeak;
  const rerollAdvice = shouldReroll
    ? '🎲 当前候选均劣于英雄基准，建议摇骰子找高胜率卡！'
    : bestCard
      ? `✅ 建议直接拿「${bestCard.name}」(${bestCard.badge})`
      : '等待局内海克斯发牌...';

  // 6. Enemy CounterTrigger Engine
  const counterAlerts: CounterAlert[] = [];
  const rules = db.compTracks.global_rules;

  const heartsteelRule = rules.counter_triggers.find((r) => r.id === 'anti_heartsteel_stack');
  if (heartsteelRule) {
    const watchSet = new Set(heartsteelRule.watch_enemy_item_ids ?? ['3084', '3083']);
    let hpStackCount = 0;
    for (const enemy of state.board.enemies) {
      for (const itemId of enemy.items) {
        if (watchSet.has(itemId)) hpStackCount += 1;
      }
    }
    if (hpStackCount >= 2) {
      const injected =
        damageProfile === 'ap'
          ? (heartsteelRule.inject_ap_item_ids ?? ['6653', '3135'])
          : (heartsteelRule.inject_ad_item_ids ?? ['3153', '3036']);
      counterAlerts.push({
        id: heartsteelRule.id,
        badge: '破钢打坦警报',
        reason: `敌方已成型 ${hpStackCount} 件心之钢/狂徒，百分比削血装优先级置顶`,
        recommendedItemIds: injected,
      });
    }
  }

  const antiHealRule = rules.counter_triggers.find((r) => r.id === 'anti_heal_urgent');
  if (antiHealRule && !state.board.allyHasAntiHeal) {
    const hasFedHealer = state.board.enemies.some(
      (e) =>
        FED_HEALER_NAMES.has(e.championName.toLowerCase()) ||
        (e.kills >= 5 && FED_HEALER_NAMES.has(e.championName.toLowerCase())),
    );
    if (hasFedHealer) {
      const injected =
        damageProfile === 'ap'
          ? (antiHealRule.inject_ap_item_ids ?? ['3916', '3165'])
          : damageProfile === 'tank'
            ? (antiHealRule.inject_tank_item_ids ?? ['3076', '3075'])
            : (antiHealRule.inject_ad_item_ids ?? ['3123', '3033']);
      counterAlerts.push({
        id: antiHealRule.id,
        badge: '800g 小重伤刚需警报',
        reason: antiHealRule.reason,
        recommendedItemIds: injected,
      });
    }
  }

  // Late-game scaling decay warning (> 480s without Heartsteel/Tear)
  let lateGameDecayWarning: string | null = null;
  if (
    state.board.gameTimeSeconds > rules.scaling_decay_after_seconds &&
    coreItemIds.some(
      (id) =>
        rules.late_game_decay_item_ids.includes(id) &&
        !state.board.ownedItemIds.includes(id),
    )
  ) {
    lateGameDecayWarning = `当前对局已超 ${Math.floor(rules.scaling_decay_after_seconds / 60)} 分钟，未买心之钢/女神泪建议跳过叠层装直接出即战力！`;
  }

  // 7. Inventory-Deducted GrayscreenBrief Shopping Plan
  const shoppingPlan = computeShoppingPlan(
    coreItemIds,
    state.board.ownedItemIds,
    state.board.currentGold,
    db.itemMetadata,
    db.itemRecipes,
    rules.tear_family_item_ids,
  );

  // Candidate tracks if not yet locked
  const candidateTracks = lockedTrack
    ? [lockedTrack]
    : tracks.filter((t) =>
        evaluatedCards.some((c) => c.matchedTrackId === t.id && c.tagType === 'pivot'),
      );

  return {
    heroId: state.heroId,
    heroName: heroStat?.name ?? `英雄 #${state.heroId}`,
    heroTitle: heroStat?.title ?? '',
    heroBaseWinRate,
    band: state.band,
    stage: state.stage,
    damageProfile,
    lockedTrack,
    candidateTracks,
    recommendedTracks,
    evaluatedCards,
    bestCardId: bestCard?.augmentId ?? null,
    shouldReroll,
    rerollAdvice,
    coreItemIds,
    coreBuildWinRate: topOrderedBuild?.win ?? null,
    coreBuildPickRate: topOrderedBuild?.pick ?? null,
    flexItemIds,
    blockedItemIds,
    counterAlerts,
    shoppingPlan,
    lateGameDecayWarning,
    mayhemProfile,
  };
}
