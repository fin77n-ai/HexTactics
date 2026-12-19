import type {
  AugmentBrief,
  BoardView,
  CardTag,
  CatalogSnapshot,
  CounterAlertView,
  EnemyHeroInput,
  HeartsteelAdviceView,
  HeroBrief,
  ItemBrief,
  ItemSlotView,
  OwnedAugmentView,
  RatingBand,
  ScoredCardView,
  SessionCommand,
  SessionProjection,
  ShoppingPlanView,
  SimulationPreset,
  TrackBrief,
  TrackSummaryView,
} from '../types/session';

const PATCH = '15.24.1';
const DDRAGON = `https://ddragon.leagueoflegends.com/cdn/${PATCH}/img`;

const HEROES: Array<HeroBrief & { skillOrder: string; coreIds: string[]; flexIds: string[]; trackIds: string[] }> = [
  { id: '96', name: '克格莫', title: '深渊巨口', slug: 'KogMaw', winRate: 0.548, pickRate: 0.049, iconUrl: `${DDRAGON}/champion/KogMaw.png`, damageProfile: 'Hybrid', tier: 1, skillOrder: 'W > Q > E', coreIds: ['3124', '3085', '3153'], flexIds: ['3091', '3139'], trackIds: ['ethereal_onhit', 'hyper_carry'] },
  { id: '42', name: '库奇', title: '英勇投弹手', slug: 'Corki', winRate: 0.516, pickRate: 0.034, iconUrl: `${DDRAGON}/champion/Corki.png`, damageProfile: 'AD', tier: 2, skillOrder: 'Q > E > W', coreIds: ['3078', '3042', '3031'], flexIds: ['3036', '3033'], trackIds: ['spellblade_burst', 'crit_artillery'] },
  { id: '63', name: '布兰德', title: '复仇焰魂', slug: 'Brand', winRate: 0.562, pickRate: 0.061, iconUrl: `${DDRAGON}/champion/Brand.png`, damageProfile: 'AP', tier: 1, skillOrder: 'W > E > Q', coreIds: ['6653', '3116', '3135'], flexIds: ['3165', '3157'], trackIds: ['infernal_dot', 'burn_control'] },
  { id: '222', name: '金克丝', title: '暴走萝莉', slug: 'Jinx', winRate: 0.539, pickRate: 0.074, iconUrl: `${DDRAGON}/champion/Jinx.png`, damageProfile: 'AD', tier: 1, skillOrder: 'Q > W > E', coreIds: ['3085', '3031', '3036'], flexIds: ['3153', '3033'], trackIds: ['hyper_carry', 'crit_artillery'] },
  { id: '81', name: '伊泽瑞尔', title: '探险家', slug: 'Ezreal', winRate: 0.504, pickRate: 0.082, iconUrl: `${DDRAGON}/champion/Ezreal.png`, damageProfile: 'Hybrid', tier: 2, skillOrder: 'Q > E > W', coreIds: ['3078', '3042', '3036'], flexIds: ['3153', '3033'], trackIds: ['spellblade_burst', 'ethereal_onhit'] },
  { id: '99', name: '拉克丝', title: '光辉女郎', slug: 'Lux', winRate: 0.531, pickRate: 0.068, iconUrl: `${DDRAGON}/champion/Lux.png`, damageProfile: 'AP', tier: 2, skillOrder: 'E > Q > W', coreIds: ['6655', '3089', '3135'], flexIds: ['3165', '3157'], trackIds: ['burn_control', 'infernal_dot'] },
];

const AUGMENTS: AugmentBrief[] = [
  { id: '1029', name: '虚幻武器', rarity: 'prismatic' },
  { id: '1225', name: '双重打击', rarity: 'prismatic' },
  { id: '1045', name: '炼狱导管', rarity: 'prismatic' },
  { id: '1004', name: '珠光护手', rarity: 'prismatic' },
  { id: '1349', name: '秘术冲拳', rarity: 'gold' },
  { id: '1088', name: '裁决使', rarity: 'gold' },
  { id: '1058', name: '全能灵魂', rarity: 'gold' },
  { id: '3086', name: '巫师之帽', rarity: 'prismatic' },
  { id: '1068', name: '海克斯科技灵魂', rarity: 'silver' },
  { id: '1152', name: '钢化你心', rarity: 'gold' },
];

const ITEMS: ItemBrief[] = [
  { id: '1043', name: '反曲之弓', gold: 700, iconUrl: `${DDRAGON}/item/1043.png` },
  { id: '1038', name: '暴风之剑', gold: 1300, iconUrl: `${DDRAGON}/item/1038.png` },
  { id: '1026', name: '爆裂魔杖', gold: 850, iconUrl: `${DDRAGON}/item/1026.png` },
  { id: '3123', name: '死刑宣告', gold: 800, iconUrl: `${DDRAGON}/item/3123.png` },
  { id: '3916', name: '湮灭宝珠', gold: 800, iconUrl: `${DDRAGON}/item/3916.png` },
  { id: '3084', name: '心之钢', gold: 3000, iconUrl: `${DDRAGON}/item/3084.png` },
  { id: '3083', name: '狂徒铠甲', gold: 3100, iconUrl: `${DDRAGON}/item/3083.png` },
  { id: '3124', name: '鬼索的狂暴之刃', gold: 3000, iconUrl: `${DDRAGON}/item/3124.png` },
  { id: '3085', name: '卢安娜的飓风', gold: 2650, iconUrl: `${DDRAGON}/item/3085.png` },
  { id: '3153', name: '破败王者之刃', gold: 3200, iconUrl: `${DDRAGON}/item/3153.png` },
  { id: '3091', name: '智慧末刃', gold: 2800, iconUrl: `${DDRAGON}/item/3091.png` },
  { id: '3139', name: '水银弯刀', gold: 3200, iconUrl: `${DDRAGON}/item/3139.png` },
  { id: '3078', name: '三相之力', gold: 3333, iconUrl: `${DDRAGON}/item/3078.png` },
  { id: '3042', name: '魔宗', gold: 2900, iconUrl: `${DDRAGON}/item/3042.png` },
  { id: '3031', name: '无尽之刃', gold: 3400, iconUrl: `${DDRAGON}/item/3031.png` },
  { id: '3036', name: '多米尼克领主的致意', gold: 3000, iconUrl: `${DDRAGON}/item/3036.png` },
  { id: '3033', name: '凡性的提醒', gold: 3200, iconUrl: `${DDRAGON}/item/3033.png` },
  { id: '6653', name: '兰德里的折磨', gold: 3000, iconUrl: `${DDRAGON}/item/6653.png` },
  { id: '3116', name: '瑞莱的冰晶节杖', gold: 2600, iconUrl: `${DDRAGON}/item/3116.png` },
  { id: '3135', name: '虚空之杖', gold: 3000, iconUrl: `${DDRAGON}/item/3135.png` },
  { id: '3165', name: '莫雷洛秘典', gold: 2950, iconUrl: `${DDRAGON}/item/3165.png` },
  { id: '3157', name: '中娅沙漏', gold: 3250, iconUrl: `${DDRAGON}/item/3157.png` },
  { id: '6655', name: '卢登的伙伴', gold: 2850, iconUrl: `${DDRAGON}/item/6655.png` },
  { id: '3089', name: '灭世者的死亡之帽', gold: 3600, iconUrl: `${DDRAGON}/item/3089.png` },
];

const TRACKS: Array<TrackBrief & { skillPriorityNote: string; keyAugments: string[]; previewItemIds: string[] }> = [
  { id: 'ethereal_onhit', name: '虚幻特效机枪', archetypeHint: '技能触发特效 · 高频百分比混伤', skillPriorityNote: '主W副Q，攻速阈值优先于纯暴击', keyAugments: ['1029', '1225'], previewItemIds: ['3124', '3085', '3153'] },
  { id: 'hyper_carry', name: '走A炮台大核', archetypeHint: '团战持续输出 · 飓风AOE收割', skillPriorityNote: '保持射程拉扯，优先成型攻速两件套', keyAugments: ['1225', '1058'], previewItemIds: ['3085', '3031', '3036'] },
  { id: 'spellblade_burst', name: '耀光技能爆发', archetypeHint: '技能穿插普攻 · 避开近战陷阱牌', skillPriorityNote: '主Q副E，拒绝秘术冲拳等近战触发陷阱', keyAugments: ['1004', '1088'], previewItemIds: ['3078', '3042', '3031'] },
  { id: 'crit_artillery', name: '暴击远程炮火', archetypeHint: '高额暴击期望 · 中后期融化前排', skillPriorityNote: '三件套暴击发力，注意敌方反伤与重伤', keyAugments: ['1004', '1058'], previewItemIds: ['3031', '3085', '3036'] },
  { id: 'infernal_dot', name: '炼狱灼烧核爆', archetypeHint: '持续灼烧刷新CD · 团战融化全队', skillPriorityNote: '主W副E，兰德里+冰杖无缝触发炼狱导管', keyAugments: ['1045', '3086'], previewItemIds: ['6653', '3116', '3135'] },
  { id: 'burn_control', name: '消耗控制法师', archetypeHint: '远程消耗拉扯 · 稳定团控', skillPriorityNote: '优先保证蓝量与穿透，切忌孤身探草', keyAugments: ['3086', '1068'], previewItemIds: ['6655', '3089', '3135'] },
];

const PRESETS: SimulationPreset[] = [
  { id: 'kogmaw_prismatic_open', label: '大嘴棱彩开局', subtitle: '虚幻武器核心，S1 三选一棱彩起手' },
  { id: 'corki_anti_trap', label: '库奇反陷阱验证', subtitle: '拦截秘术冲拳伪高胜陷阱牌' },
  { id: 'grayscreen_1650g', label: '1650G 灰屏购物', subtitle: '已持反曲弓，智能抵扣补齐关键散件' },
  { id: 'vs_heartsteel_soraka', label: '双心之钢+肥奶妈', subtitle: '触发破钢+重伤双反制警报' },
  { id: 'brand_infernal', label: '火男炼狱导管', subtitle: '炼狱灼烧流派成型，推荐巫师之帽' },
];

const ITEM_MAP = new Map(ITEMS.map((i) => [i.id, i]));
const AUG_MAP = new Map(AUGMENTS.map((a) => [a.id, a]));
const HERO_MAP = new Map(HEROES.map((h) => [h.id, h]));

interface PreviewState {
  heroId: string;
  band: RatingBand;
  stage: number;
  ownedAugmentIds: string[];
  offeredAugments: string[];
  lastOfferedAugmentIds: string[];
  selectedTrackId: string | null;
  gameTimeSeconds: number;
  currentGold: number;
  isDead: boolean;
  respawnTimer: number;
  ownedItemIds: string[];
  allyHasAntiHeal: boolean;
  enemies: EnemyHeroInput[];
  enemyMeleeOverride: number | null;
  enemyThreatTags: string[];
  showHud: boolean;
  showDrawer: boolean;
  drawerPinned: boolean;
  drawerOffsetX: number;
  drawerOffsetY: number;
  overlayInteractive: boolean;
  coachTip: string | null;
}

const MELEE_RE =
  /aatrox|mundo|garen|darius|sett|sion|ornn|malphite|leona|nautilus|braum|alistar|tahm|chogath|mordekaiser|volibear|zac|sejuani|amumu|rammus|shen|maokai|poppy|taric|blitzcrank|thresh|rell|ksante|illaoi|nasus|jax|irelia|yasuo|yone|zed|talon|fizz|katarina|akali|ekko|sylas|viego|warwick|vi|jarvan|leesin|xin|hecarim|udyr|skarner|trundle|olaf|renekton|camille|fiora|riven|wukong|pantheon|kled|yorick|tryndamere|masteryi|diana/i;

function computeHeartsteelAdvice(st: PreviewState): HeartsteelAdviceView {
  let enemyMeleeCount: number | null = null;
  let source: HeartsteelAdviceView['source'] = 'none';
  if (st.enemyMeleeOverride !== null) {
    enemyMeleeCount = st.enemyMeleeOverride;
    source = 'manual';
  } else if (st.enemies.length > 0) {
    enemyMeleeCount = st.enemies.filter((e) => MELEE_RE.test(e.championName)).length;
    source = 'live2999';
  }

  if (enemyMeleeCount === null) {
    return {
      verdict: 'unknown',
      badge: '待评估 · 请点选敌方近战数',
      enemyMeleeCount: null,
      source: 'none',
      reason: '未检测到敌方阵容，点击下方按钮即可一键评估心之钢 / 钢化你心叠层环境。',
      recommendedAltItem: null,
    };
  }
  if (enemyMeleeCount >= 3) {
    return {
      verdict: 'strong_buy',
      badge: '爽叠环境 · 强烈推荐',
      enemyMeleeCount,
      source,
      reason: `敌方 ${enemyMeleeCount} 名近战，团战极易触发心之钢与「钢化你心」叠层，中后期收益拉满！`,
      recommendedAltItem: null,
    };
  }
  if (enemyMeleeCount === 2) {
    return {
      verdict: 'situational',
      badge: '均衡环境 · 视阵容选择',
      enemyMeleeCount,
      source,
      reason: '敌方 2 名近战，叠层速度中等；若我方缺前排或已拿到钢化你心可出心之钢。',
      recommendedAltItem: null,
    };
  }
  return {
    verdict: 'trap_avoid',
    badge: '难叠陷阱 · 建议避坑',
    enemyMeleeCount,
    source,
    reason: `敌方仅 ${enemyMeleeCount} 名近战，远程拉扯极难叠层！建议跳过心之钢 / 钢化你心，改出狂徒铠甲。`,
    recommendedAltItem: itemSlot('3083'),
  };
}

function fallbackItemIconUrl(id: string): string {
  const trimmed = id.trim();
  const base4 =
    trimmed === '228002'
      ? '3089'
      : trimmed.replace(/^(?:12|22|32|44|66|99)(\d{4})$/, '$1');
  return `https://game.gtimg.cn/images/lol/act/img/item/${base4}.png`;
}

function itemSlot(id: string): ItemSlotView {
  const item = ITEM_MAP.get(id);
  return item
    ? { id: item.id, name: item.name, iconUrl: item.iconUrl, gold: item.gold }
    : { id, name: `装备 ${id}`, iconUrl: fallbackItemIconUrl(id), gold: 1000 };
}

function ownedAugView(id: string): OwnedAugmentView {
  const aug = AUG_MAP.get(id);
  return aug
    ? { id: aug.id, name: aug.name, rarity: aug.rarity, desc: aug.desc ?? '', iconUrl: `/augments/${aug.id}.png` }
    : { id, name: `海克斯 ${id}`, rarity: 'silver', desc: '', iconUrl: `/augments/${id}.png` };
}

function createDefaultState(): PreviewState {
  return {
    heroId: '96',
    band: 'all',
    stage: 1,
    ownedAugmentIds: [],
    offeredAugments: ['1029', '1225', '1045'],
    lastOfferedAugmentIds: ['1029', '1225', '1045'],
    selectedTrackId: null,
    gameTimeSeconds: 260,
    currentGold: 1800,
    isDead: false,
    respawnTimer: 0,
    ownedItemIds: ['1043'],
    allyHasAntiHeal: true,
    enemies: [],
    enemyMeleeOverride: null,
    enemyThreatTags: [],
    showHud: true,
    showDrawer: true,
    drawerPinned: false,
    drawerOffsetX: 0,
    drawerOffsetY: 0,
    overlayInteractive: true,
    coachTip: '浏览器预览模式已就绪 · 启动 Tauri 桌面端可连接 2999 实时对局与屏幕 OCR',
  };
}

function buildProjection(st: PreviewState): SessionProjection {
  const hero = HERO_MAP.get(st.heroId) ?? HEROES[0]!;
  const bandBonus = st.band === 'top' ? 0.014 : 0;
  const heartsteelAdvice = computeHeartsteelAdvice(st);
  const recommendedTracks: TrackSummaryView[] = hero.trackIds
    .map<TrackSummaryView | null>((tid, idx) => {
      const t = TRACKS.find((x) => x.id === tid);
      if (!t) return null;
      const synergyHits = st.ownedAugmentIds.filter((a) => t.keyAugments.includes(a)).length;
      const itemHits = st.ownedItemIds.filter((i) => t.previewItemIds.includes(i)).length;
      const affinityScore = Number(Math.min(99, 76 + synergyHits * 12 + itemHits * 4 - idx * 6).toFixed(1));
      const liveReason =
        st.selectedTrackId === t.id
          ? '已手动锁定此流派，海克斯与出装按此流派重排'
          : synergyHits > 0 && itemHits > 0
            ? `已拿 ${synergyHits} 张核心海克斯 + ${itemHits} 件核心装实时重算`
            : synergyHits > 0
              ? `已拿 ${synergyHits} 张核心海克斯，实时适配度飙升`
              : itemHits > 0
                ? `已出 ${itemHits} 件核心装备，实时重算推荐`
                : '基于当前英雄胜率与版本基准实时评估';
      const targetAugIds = Array.from(new Set([...t.keyAugments, '1058', '1088'])).slice(0, 4);
      return {
        id: t.id,
        name: t.name,
        archetypeHint: t.archetypeHint,
        skillPriorityNote: t.skillPriorityNote,
        isManuallySelected: st.selectedTrackId === t.id,
        affinityScore,
        liveReason,
        coreItemPreviews: t.previewItemIds.map(itemSlot),
        targetAugments: targetAugIds.map(ownedAugView),
      };
    })
    .filter((x): x is TrackSummaryView => x !== null)
    .sort((a, b) => b.affinityScore - a.affinityScore);

  const activeTrack =
    (st.selectedTrackId ? recommendedTracks.find((t) => t.id === st.selectedTrackId) : recommendedTracks[0]) ?? null;
  const activeTrackDef = activeTrack ? TRACKS.find((t) => t.id === activeTrack.id) : null;
  const trackShift = st.selectedTrackId ? (st.selectedTrackId.length % 5) - 2 : 0;

  const scoredCards: ScoredCardView[] = st.offeredAugments.map((augId, slotIndex) => {
    const aug = AUG_MAP.get(augId) ?? { id: augId, name: `海克斯 ${augId}`, rarity: 'silver' as const };
    const isHeartsteelAug = augId === '1152';
    const isTrap =
      (hero.id === '42' && augId === '1349') ||
      (isHeartsteelAug && heartsteelAdvice.verdict === 'trap_avoid');
    const isHeartsteelBoost = isHeartsteelAug && heartsteelAdvice.verdict === 'strong_buy';
    const isKey = isHeartsteelBoost || (activeTrackDef?.keyAugments.includes(augId) ?? false);
    const baseDelta = isTrap
      ? isHeartsteelAug
        ? -0.038
        : -0.042
      : isHeartsteelBoost
        ? 0.046 + bandBonus
        : isKey
          ? 0.048 + bandBonus
          : aug.rarity === 'prismatic'
            ? 0.024
            : 0.009;
    const score = isTrap
      ? isHeartsteelAug
        ? 35
        : 32
      : isHeartsteelBoost
        ? 92
        : isKey
          ? Math.min(99, 94 - slotIndex * 2 + (st.selectedTrackId ? 2 : 0))
          : Math.max(40, (aug.rarity === 'prismatic' ? 79 - slotIndex : 66 - slotIndex) + trackShift);
    const tag: CardTag = isTrap
      ? 'trap'
      : isHeartsteelBoost
        ? 'synergy'
        : isKey && slotIndex === 0
          ? 'best_pivot'
          : isKey
            ? 'synergy'
            : aug.rarity === 'prismatic'
              ? 'stat_high'
              : 'neutral';
    const badge = isTrap
      ? isHeartsteelAug
        ? '难叠避坑'
        : '陷阱避雷'
      : isHeartsteelBoost
        ? '爽叠质变'
        : tag === 'best_pivot'
          ? '流派质变'
          : tag === 'synergy'
            ? '轨道联动'
            : '稳健高胜';
    const rationale = isTrap
      ? isHeartsteelAug
        ? '敌方近战过少（≤1），钢化你心极难叠层，强烈建议跳过！'
        : '库奇为远程技能射手，近战触发类海克斯实际收益极低，强烈建议避开。'
      : isHeartsteelBoost
        ? '敌方近战充足（3+），钢化你心叠层极快，中后期血量与伤害收益拉满！'
        : isKey
          ? `与「${activeTrack?.name ?? '核心流派'}」高度契合，可显著放大中后期团战上限。`
          : '基础胜率稳定，无核心质变牌时可作为过渡选择。';

    return {
      slotIndex,
      augmentId: aug.id,
      name: aug.name,
      rarity: aug.rarity,
      score,
      winRate: Number((hero.winRate + baseDelta).toFixed(4)),
      deltaWinRate: Number(baseDelta.toFixed(4)),
      games: isTrap ? 420 : 18400,
      lowSample: isTrap,
      opggEndorsed: isKey,
      opggTier: isKey ? 1 : isTrap ? 5 : 2,
      tag,
      badge,
      rationale,
    };
  });

  const bestScore = scoredCards.reduce((m, c) => Math.max(m, c.score), 0);
  const shouldReroll = scoredCards.length > 0 && bestScore < 72;
  const rerollReason = shouldReroll
    ? '当前候选最高分低于 72，建议消耗一次刷新寻找流派质变牌。'
    : '已有高契合度核心牌，直接锁定即可。';

  const heartsteelEnemies = st.enemies.filter((e) => e.itemIds.includes('3084'));
  const healerEnemies = st.enemies.filter((e) => /soraka|aatrox|mundo|sona|yuumi/i.test(e.championName));
  const counterAlerts: CounterAlertView[] = [];
  if (heartsteelEnemies.length >= 2) {
    counterAlerts.push({
      id: 'anti_heartsteel',
      badge: '破钢警报',
      reason: `敌方 ${heartsteelEnemies.length} 名英雄已出心之钢，优先补百分比生命值伤害装备。`,
      recommendedItems: [itemSlot(hero.damageProfile === 'AP' ? '6653' : '3153'), itemSlot(hero.damageProfile === 'AP' ? '3135' : '3036')],
    });
  }
  if (healerEnemies.length > 0 && !st.allyHasAntiHeal) {
    counterAlerts.push({
      id: 'anti_heal',
      badge: '重伤警报',
      reason: `敌方存在强回复核心（${healerEnemies.map((e) => e.championName).join(' / ')}）且我方缺少重伤。`,
      recommendedItems: [itemSlot(hero.damageProfile === 'AP' ? '3916' : '3123'), itemSlot(hero.damageProfile === 'AP' ? '3165' : '3033')],
    });
  }

  const coreItems = hero.coreIds
    .map((id) => (id === '3084' && heartsteelAdvice.verdict === 'trap_avoid' ? '3083' : id))
    .map(itemSlot);
  const targetItem = coreItems.find((i) => !st.ownedItemIds.includes(i.id)) ?? coreItems[0] ?? null;
  const urgentCounterItem = counterAlerts.find((a) => a.id === 'anti_heal')?.recommendedItems[0] ?? null;
  const deductedGold = st.ownedItemIds.includes('1043') && targetItem?.id === '3124' ? 700 : 0;
  const effectiveCost = Math.max(0, (targetItem?.gold ?? 0) - deductedGold);
  const canCompleteNow = Boolean(targetItem && st.currentGold >= effectiveCost);
  const remainingGoldToFinish = Math.max(0, effectiveCost - st.currentGold);
  const immediateBuys: ItemSlotView[] = [];
  if (urgentCounterItem && st.currentGold >= urgentCounterItem.gold) immediateBuys.push(urgentCounterItem);
  if (canCompleteNow && targetItem) {
    immediateBuys.push(targetItem);
  } else if (st.currentGold >= 850) {
    immediateBuys.push(itemSlot(hero.damageProfile === 'AP' ? '1026' : '1043'));
  }

  const shoppingPlan: ShoppingPlanView = {
    targetItem,
    urgentCounterItem,
    canCompleteNow,
    remainingGoldToFinish,
    deductedGold,
    immediateBuys,
    rationale: urgentCounterItem
      ? `优先 800G 补出「${urgentCounterItem.name}」压制敌方回复，剩余金币推进「${targetItem?.name ?? '核心装'}」。`
      : canCompleteNow && targetItem
        ? `当前 ${st.currentGold}G 已可直接合成「${targetItem.name}」${deductedGold > 0 ? `（已抵扣散件 ${deductedGold}G）` : ''}。`
        : `距离「${targetItem?.name ?? '核心装'}」还差 ${remainingGoldToFinish}G，建议先补散件保持战力。`,
  };

  const board: BoardView = {
    gameTimeSeconds: st.gameTimeSeconds,
    currentGold: st.currentGold,
    isDead: st.isDead,
    respawnTimer: st.respawnTimer,
    ownedItems: st.ownedItemIds.map(itemSlot),
    allyHasAntiHeal: st.allyHasAntiHeal,
    enemies: st.enemies,
    enemyMeleeOverride: st.enemyMeleeOverride,
    enemyThreatTags: st.enemyThreatTags,
  };

  return {
    state: {
      heroId: hero.id,
      band: st.band,
      stage: st.stage,
      ownedAugments: st.ownedAugmentIds.map(ownedAugView),
      offeredAugments: st.offeredAugments,
      lastOfferedAugments: st.lastOfferedAugmentIds.map(ownedAugView),
      selectedTrackId: st.selectedTrackId,
      board,
      hasLiveMatch: false,
    },
    plan: {
      heroId: hero.id,
      heroName: hero.name,
      heroTitle: hero.title,
      heroIconUrl: hero.iconUrl,
      heroBaseWinRate: Number((hero.winRate + bandBonus).toFixed(4)),
      damageProfile: hero.damageProfile,
      activeTrack,
      recommendedTracks,
      scoredCards,
      shouldReroll,
      rerollReason,
      skillOrder: hero.skillOrder,
      skillPriorityNote: activeTrack?.skillPriorityNote ?? '按常规高胜加点推进',
      coreItems,
      coreBuildWinRate: Number((hero.winRate + 0.031 + bandBonus).toFixed(4)),
      coreBuildPickRate: 0.284,
      coreBuildSource: activeTrack ? 'track_blended' : 'hero_stats',
      flexItems: hero.flexIds.map(itemSlot),
      counterAlerts,
      heartsteelAdvice,
      lateGameDecayWarning: st.gameTimeSeconds > 900 ? '对局已进入大后期，注意保命装与先手开团距离。' : null,
      shoppingPlan,
      buildPhaseLabel:
        st.selectedTrackId && activeTrack
          ? `已锁定 · ${activeTrack.name}`
          : '大数据高胜率核心',
      pivotReforgeHint: null,
      starterBuilds: [],
      recommendedBoots: [],
    },
    ui: {
      showHud: st.showHud,
      showDrawer: st.showDrawer,
      drawerPinned: st.drawerPinned,
      drawerOffsetX: st.drawerOffsetX,
      drawerOffsetY: st.drawerOffsetY,
      overlayInteractive: st.overlayInteractive,
      coachTip: st.coachTip,
      byokConfigured: false,
      shopWindowMode: st.isDead ? 'grayscreen' : 'none',
    },
    sensors: {
      mode: 'browser_preview',
      visionStatus: 'disconnected',
      visionDetail: '浏览器预览模式未连接屏幕 OCR（仅 Tauri 桌面端可用）',
      liveClientStatus: 'disconnected',
      liveClientDetail: '未检测到本地 127.0.0.1:2999 对局接口',
      lcuStatus: 'disconnected',
      lcuDetail: '浏览器预览模式未连接 LCU 客户端',
    },
    champSelect: null,
  };
}

export function createBrowserFallback() {
  let state = createDefaultState();
  let disposed = false;
  const listeners = new Set<(proj: SessionProjection) => void>();
  const channel = typeof BroadcastChannel !== 'undefined' ? new BroadcastChannel('hextactics-preview') : null;

  const notify = (broadcast = true) => {
    const proj = buildProjection(state);
    listeners.forEach((fn) => fn(proj));
    if (broadcast && channel && !disposed) {
      channel.postMessage({ type: 'state', state });
    }
    return proj;
  };

  if (channel) {
    channel.onmessage = (ev: MessageEvent<{ type: string; state?: PreviewState }>) => {
      if (ev.data?.type === 'state' && ev.data.state) {
        state = ev.data.state;
        notify(false);
      }
    };
  }

  const dispatch = (command: SessionCommand): SessionProjection => {
    switch (command.type) {
      case 'select_hero':
        state = { ...state, heroId: command.heroId, selectedTrackId: null };
        break;
      case 'set_band':
        state = { ...state, band: command.band };
        break;
      case 'select_track':
        state = { ...state, selectedTrackId: command.trackId };
        break;
      case 'cycle_track': {
        const cur = buildProjection(state);
        const ids: Array<string | null> = [null, ...cur.plan.recommendedTracks.map((t) => t.id)];
        const idx = ids.indexOf(state.selectedTrackId);
        state = { ...state, selectedTrackId: ids[(idx + 1) % ids.length] ?? null };
        break;
      }
      case 'lock_augment':
        if (!state.ownedAugmentIds.includes(command.augmentId)) {
          state = {
            ...state,
            ownedAugmentIds: [...state.ownedAugmentIds, command.augmentId],
            offeredAugments: [],
            stage: state.ownedAugmentIds.length + 1,
            showDrawer: state.drawerPinned ? state.showDrawer : false,
          };
        }
        break;
      case 'remove_augment':
        state = {
          ...state,
          ownedAugmentIds: state.ownedAugmentIds.filter((id) => id !== command.augmentId),
        };
        break;
      case 'replace_last_augment': {
        const nextOwned =
          state.ownedAugmentIds.length === 0
            ? [command.augmentId]
            : [
                ...state.ownedAugmentIds.slice(0, -1).filter((id) => id !== command.augmentId),
                command.augmentId,
              ];
        state = {
          ...state,
          ownedAugmentIds: nextOwned,
          stage: Math.max(state.stage, nextOwned.length),
        };
        break;
      }
      case 'offer_cards':
        state = {
          ...state,
          offeredAugments: command.augmentIds,
          lastOfferedAugmentIds: [...command.augmentIds],
          stage: command.isReroll ? state.stage : Math.max(state.stage, state.ownedAugmentIds.length + 1),
        };
        break;
      case 'update_board':
        state = {
          ...state,
          currentGold: command.patch.currentGold ?? state.currentGold,
          gameTimeSeconds: command.patch.gameTimeSeconds ?? state.gameTimeSeconds,
          isDead: command.patch.isDead ?? state.isDead,
          respawnTimer: command.patch.respawnTimer ?? state.respawnTimer,
          ownedItemIds: command.patch.ownedItemIds ?? state.ownedItemIds,
          allyHasAntiHeal: command.patch.allyHasAntiHeal ?? state.allyHasAntiHeal,
          enemies: command.patch.enemies ?? state.enemies,
          enemyMeleeOverride:
            command.patch.enemyMeleeOverride !== undefined
              ? command.patch.enemyMeleeOverride
              : state.enemyMeleeOverride,
        };
        break;
      case 'load_preset':
        if (command.presetId === 'kogmaw_prismatic_open') {
          state = { ...createDefaultState(), heroId: '96', stage: 1, offeredAugments: ['1029', '1225', '1045'] };
        } else if (command.presetId === 'corki_anti_trap') {
          state = { ...createDefaultState(), heroId: '42', stage: 2, ownedAugmentIds: ['1004'], offeredAugments: ['1349', '1088', '1058'] };
        } else if (command.presetId === 'grayscreen_1650g') {
          state = { ...createDefaultState(), heroId: '96', stage: 3, ownedAugmentIds: ['1029'], offeredAugments: [], isDead: true, currentGold: 1650, ownedItemIds: ['1043'] };
        } else if (command.presetId === 'vs_heartsteel_soraka') {
          state = {
            ...state,
            isDead: true,
            currentGold: 1650,
            allyHasAntiHeal: false,
            enemies: [
              { championName: 'Aatrox', kills: 8, itemIds: ['3084'] },
              { championName: 'DrMundo', kills: 5, itemIds: ['3084'] },
              { championName: 'Soraka', kills: 2, itemIds: ['3107'] },
            ],
          };
        } else if (command.presetId === 'brand_infernal') {
          state = { ...createDefaultState(), heroId: '63', stage: 2, ownedAugmentIds: ['1045'], offeredAugments: ['3086', '1029', '1068'] };
        }
        break;
      case 'toggle_hud':
        state = { ...state, showHud: !state.showHud };
        break;
      case 'toggle_drawer':
        state = { ...state, showDrawer: !state.showDrawer };
        break;
      case 'set_drawer_pinned':
        state = { ...state, drawerPinned: command.pinned ?? !state.drawerPinned };
        break;
      case 'nudge_drawer_offset':
        state = command.reset
          ? { ...state, drawerOffsetX: 0, drawerOffsetY: 0 }
          : {
              ...state,
              drawerOffsetX: state.drawerOffsetX + command.dx,
              drawerOffsetY: state.drawerOffsetY + command.dy,
            };
        break;
      case 'set_overlay_interactive':
        state = { ...state, overlayInteractive: command.interactive ?? !state.overlayInteractive };
        break;
      case 'toggle_owned_item': {
        const exists = state.ownedItemIds.includes(command.itemId);
        state = {
          ...state,
          ownedItemIds: exists
            ? state.ownedItemIds.filter((id) => id !== command.itemId)
            : [...state.ownedItemIds, command.itemId],
        };
        break;
      }
      case 'set_enemy_melee_count':
        state = { ...state, enemyMeleeOverride: command.count };
        break;
      case 'toggle_threat_tag': {
        const hasTag = state.enemyThreatTags.includes(command.tag);
        state = {
          ...state,
          enemyThreatTags: hasTag
            ? state.enemyThreatTags.filter((t) => t !== command.tag)
            : [...state.enemyThreatTags, command.tag],
        };
        break;
      }
      case 'dismiss_offer':
        state = { ...state, offeredAugments: [] };
        break;
      case 'trigger_rescan':
        state = { ...state, coachTip: '已触发手动重扫（预览模式下保持当前候选牌）' };
        break;
      case 'reset_match':
        state = { ...createDefaultState(), offeredAugments: [], lastOfferedAugmentIds: [], ownedAugmentIds: [] };
        break;
    }
    return notify(true);
  };

  const getCatalog = (): CatalogSnapshot => ({
    patch: PATCH,
    heroes: HEROES.map(({ id, name, title, slug, winRate, pickRate, iconUrl, damageProfile, tier }) => ({
      id,
      name,
      title,
      slug,
      winRate,
      pickRate,
      iconUrl,
      damageProfile,
      tier,
    })),
    augments: AUGMENTS,
    items: ITEMS,
    tracks: TRACKS.map(({ id, name, archetypeHint }) => ({ id, name, archetypeHint })),
    presets: PRESETS,
  });

  const subscribe = (listener: (proj: SessionProjection) => void) => {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  };

  const dispose = () => {
    disposed = true;
    listeners.clear();
    if (channel) {
      channel.onmessage = null;
      channel.close();
    }
  };

  return {
    getSession: () => buildProjection(state),
    getCatalog,
    dispatch,
    subscribe,
    dispose,
  };
}
