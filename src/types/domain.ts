export type StatBand = 'all' | 'top';
export type AugmentRarity = 'silver' | 'gold' | 'prismatic';
export type DamageProfile = 'ad' | 'ap' | 'tank';

export interface HeroStat {
  name: string;
  title: string;
  games: number;
  wins: number;
  win_rate: number;
  pick_rate: number;
  rank: number;
  low_sample: boolean;
}

export interface AugmentMeta {
  name: string;
  rarity: AugmentRarity;
}

export interface ItemMeta {
  name: string;
  total: number;
  category: string;
  icon: string;
  into?: string[];
  types?: string[];
}

export interface RecipeComponent {
  id: string;
  name: string;
  total: number;
}

export interface ItemRecipe {
  name: string;
  total: number;
  components?: RecipeComponent[];
}

export interface CoreBuildEntry {
  items: string[];
  ordered: boolean;
  games: number;
  wins: number;
  win: number;
  pick: number;
}

export interface HeroAugmentStat {
  games: number;
  wins: number;
  win_rate: number;
  low_sample: boolean;
}

export interface HeroItemStat {
  games: number;
  wins: number;
  win_rate: number;
  low_sample: boolean;
}

export interface HeroAugmentItemEntry {
  item: string;
  name: string;
  games: number;
  wins: number;
  low_sample: boolean;
  control?: { games: number; wins: number };
}

export interface HeroAugmentItemGroup {
  baseline?: { games: number; wins: number };
  items: HeroAugmentItemEntry[];
}

export interface CounterTriggerRule {
  id: string;
  condition: string;
  watch_enemy_item_ids?: string[];
  team_grievous_item_ids?: string[];
  inject_ad_item_ids?: string[];
  inject_ap_item_ids?: string[];
  inject_tank_item_ids?: string[];
  badge: string;
  reason: string;
}

export interface CompTrack {
  id: string;
  name: string;
  archetype_hint: string;
  pivot_augment_ids: string[];
  synergy_augment_ids: string[];
  anti_trap_augment_ids: string[];
  anti_trap_item_ids: string[];
  core_item_ids: string[];
  skill_priority_note: string;
}

export interface CompTracksConfig {
  schema_version: number;
  patch_verified: string;
  global_rules: {
    scaling_decay_after_seconds: number;
    late_game_decay_item_ids: string[];
    tear_family_item_ids: string[];
    counter_triggers: CounterTriggerRule[];
  };
  tracks: CompTrack[];
}

export interface AramhexMeta {
  patch: string;
  low_sample_threshold: number;
  excluded_augments: Record<string, string>;
  equipment?: {
    excluded_augment_ids?: number[];
  };
}

export interface OpggMayhemChampion {
  slug: string;
  name: string;
  tier: number;
  rank: number;
  skill_priority: string[];
  skill_order_str: string;
  summoner_spells: Array<{ id: number; name: string }>;
  starter_builds: string[][];
  boots: string[];
  core_builds?: string[][];
  top_augments: Array<{ id: number; name: string }>;
}

export interface OpggMayhemDataset {
  meta: {
    source: string;
    mode: string;
    patch: string;
    champion_count: number;
    extracted_at: string;
  };
  extra_items_zh: Record<string, string>;
  champions: Record<string, OpggMayhemChampion>;
}

export interface MayhemHeroProfile {
  mayhemTier: number;
  mayhemRank: number;
  skillOrder: string;
  summonerSpells: string[];
  starterBuilds: string[][];
  recommendedBoots: string[];
  opggTopAugmentIds: string[];
  opggTopAugmentNames: string[];
}

export interface StatsDb {
  meta: AramhexMeta;
  heroesAll: Record<string, HeroStat>;
  heroesTop: Record<string, HeroStat>;
  augments: Record<string, AugmentMeta>;
  itemMetadata: Record<string, ItemMeta>;
  itemRecipes: Record<string, ItemRecipe>;
  coreBuilds: Record<string, CoreBuildEntry[]>;
  heroAugmentsAll: Record<string, Record<string, HeroAugmentStat>>;
  heroAugmentsTop: Record<string, Record<string, HeroAugmentStat>>;
  heroItems: Record<string, Record<string, HeroItemStat>>;
  heroAugmentItems: Record<string, Record<string, HeroAugmentItemGroup>>;
  compTracks: CompTracksConfig;
  mayhemChampions: OpggMayhemDataset;
}

export interface EnemyPlayerSnapshot {
  championName: string;
  kills: number;
  items: string[];
}

export interface BoardSnapshot {
  heroId: string;
  isDead: boolean;
  currentGold: number;
  gameTimeSeconds: number;
  ownedItemIds: string[];
  allyHasAntiHeal: boolean;
  enemies: EnemyPlayerSnapshot[];
}

export interface MatchState {
  heroId: string;
  band: StatBand;
  stage: 1 | 2 | 3;
  ownedAugments: string[];
  offeredAugments: string[];
  lastOfferMs: number | null;
  rerollCountInStage: number;
  provisionalAutoLockId?: string | null;
  selectedTrackId?: string | null;
  board: BoardSnapshot;
}

export type CardTagType = 'pivot' | 'synergy' | 'trap' | 'stat_high' | 'neutral';

export interface EvaluatedCard {
  augmentId: string;
  name: string;
  rarity: AugmentRarity;
  score: number;
  winRate: number | null;
  deltaVsHeroBase: number;
  games: number;
  lowSample: boolean;
  excluded: boolean;
  tagType: CardTagType;
  badge: string;
  reason: string;
  matchedTrackId?: string;
  matchedTrackName?: string;
  opggMayhemEndorsed?: boolean;
}

export interface CounterAlert {
  id: string;
  badge: string;
  reason: string;
  recommendedItemIds: string[];
}

export interface ShoppingPlan {
  targetItemId: string | null;
  targetItemName: string;
  targetItemTotal: number;
  remainingGoldToFinish: number;
  canCompleteNow: boolean;
  deductedOwnedComponents: RecipeComponent[];
  recommendedBuys: RecipeComponent[];
  tearEarlyBuyRecommended: boolean;
  goldLeftAfterBuys: number;
}

export interface TacticalPlan {
  heroId: string;
  heroName: string;
  heroTitle: string;
  heroBaseWinRate: number;
  band: StatBand;
  stage: 1 | 2 | 3;
  damageProfile: DamageProfile;
  lockedTrack: CompTrack | null;
  candidateTracks: CompTrack[];
  recommendedTracks: CompTrack[];
  evaluatedCards: EvaluatedCard[];
  bestCardId: string | null;
  shouldReroll: boolean;
  rerollAdvice: string;
  coreItemIds: string[];
  coreBuildWinRate: number | null;
  coreBuildPickRate: number | null;
  flexItemIds: string[];
  blockedItemIds: string[];
  counterAlerts: CounterAlert[];
  shoppingPlan: ShoppingPlan;
  lateGameDecayWarning: string | null;
  mayhemProfile: MayhemHeroProfile | null;
}
