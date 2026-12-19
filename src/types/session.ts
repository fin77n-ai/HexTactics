export type RatingBand = 'all' | 'top';
export type AugmentRarity = 'silver' | 'gold' | 'prismatic';
export type CardTag =
  | 'best_pivot'
  | 'pivot'
  | 'synergy'
  | 'stat_high'
  | 'quest'
  | 'neutral'
  | 'trap';

export interface HeroBrief {
  id: string;
  name: string;
  title: string;
  slug: string;
  winRate: number;
  pickRate: number;
  iconUrl: string;
  damageProfile: 'AD' | 'AP' | 'Hybrid' | 'Tank';
  tier: number;
}

export interface AugmentBrief {
  id: string;
  name: string;
  rarity: AugmentRarity;
  desc?: string;
  iconUrl?: string;
}

export interface ItemBrief {
  id: string;
  name: string;
  gold: number;
  iconUrl: string;
}

export interface TrackBrief {
  id: string;
  name: string;
  archetypeHint: string;
}

export interface SimulationPreset {
  id: string;
  label: string;
  subtitle: string;
}

export interface CatalogSnapshot {
  patch: string;
  heroes: HeroBrief[];
  augments: AugmentBrief[];
  items: ItemBrief[];
  tracks: TrackBrief[];
  presets: SimulationPreset[];
}

export interface ItemSlotView {
  id: string;
  name: string;
  iconUrl: string;
  gold: number;
}

export interface OwnedAugmentView {
  id: string;
  name: string;
  rarity: AugmentRarity;
  desc?: string;
  iconUrl?: string;
}

export interface AugmentBadgeView {
  id: string;
  name: string;
  rarity: AugmentRarity;
  desc?: string;
  iconUrl?: string;
}

export interface EnemyHeroInput {
  championName: string;
  kills: number;
  itemIds: string[];
}

export interface BoardPatchInput {
  currentGold?: number;
  gameTimeSeconds?: number;
  isDead?: boolean;
  respawnTimer?: number;
  ownedItemIds?: string[];
  allyHasAntiHeal?: boolean;
  enemies?: EnemyHeroInput[];
  enemyMeleeOverride?: number | null;
}

export interface BoardView {
  gameTimeSeconds: number;
  currentGold: number;
  isDead: boolean;
  respawnTimer?: number;
  ownedItems: ItemSlotView[];
  allyHasAntiHeal: boolean;
  enemies: EnemyHeroInput[];
  enemyMeleeOverride: number | null;
  enemyThreatTags?: string[];
}

export interface RoiDiagnosticResult {
  path: string;
  resolution: string;
  source: string;
}

export interface TrackSummaryView {
  id: string;
  name: string;
  archetypeHint: string;
  skillPriorityNote: string;
  isManuallySelected: boolean;
  affinityScore: number;
  liveReason: string;
  coreItemPreviews: ItemSlotView[];
  targetAugments?: AugmentBadgeView[];
}

export interface HeartsteelAdviceView {
  verdict: 'strong_buy' | 'situational' | 'trap_avoid' | 'unknown';
  badge: string;
  enemyMeleeCount: number | null;
  source: 'live2999' | 'manual' | 'none';
  reason: string;
  recommendedAltItem: ItemSlotView | null;
}

export interface ScoredCardView {
  slotIndex: number;
  augmentId: string;
  name: string;
  rarity: AugmentRarity;
  score: number;
  winRate: number;
  deltaWinRate: number;
  games: number;
  lowSample: boolean;
  opggEndorsed: boolean;
  opggTier: number | null;
  tag: CardTag;
  badge: string;
  rationale: string;
  desc?: string;
  iconUrl?: string;
}

export interface CounterAlertView {
  id: string;
  badge: string;
  reason: string;
  recommendedItems: ItemSlotView[];
}

export interface ShoppingPlanView {
  targetItem: ItemSlotView | null;
  urgentCounterItem: ItemSlotView | null;
  canCompleteNow: boolean;
  remainingGoldToFinish: number;
  deductedGold: number;
  immediateBuys: ItemSlotView[];
  rationale: string;
}

export interface TacticalPlanView {
  heroId: string;
  heroName: string;
  heroTitle: string;
  heroIconUrl: string;
  heroBaseWinRate: number;
  damageProfile: 'AD' | 'AP' | 'Hybrid' | 'Tank';
  activeTrack: TrackSummaryView | null;
  recommendedTracks: TrackSummaryView[];
  scoredCards: ScoredCardView[];
  shouldReroll: boolean;
  rerollReason: string;
  skillOrder: string;
  skillPriorityNote: string;
  coreItems: ItemSlotView[];
  coreBuildWinRate: number | null;
  coreBuildPickRate: number | null;
  coreBuildSource: string;
  flexItems: ItemSlotView[];
  counterAlerts: CounterAlertView[];
  heartsteelAdvice: HeartsteelAdviceView;
  lateGameDecayWarning: string | null;
  shoppingPlan: ShoppingPlanView;
  buildPhaseLabel?: string;
  pivotReforgeHint?: string | null;
  starterBuilds?: ItemSlotView[][];
  recommendedBoots?: ItemSlotView[];
}

export interface ChampSelectHeroEntryView {
  heroId: string;
  name: string;
  title: string;
  iconUrl: string;
  winRate: number;
  pickRate: number;
  tier: number;
  isCurrentPick: boolean;
  deltaVsCurrent: number;
}

export interface ChampSelectRadarView {
  active: boolean;
  phase: string;
  timeLeftSec: number;
  currentHero: ChampSelectHeroEntryView | null;
  benchHeroes: ChampSelectHeroEntryView[];
  bestSwapHeroId: string | null;
  swapAdvice: string;
}

export interface SensorHealthView {
  mode: string;
  visionStatus: string;
  visionDetail: string;
  liveClientStatus: string;
  liveClientDetail: string;
  lcuStatus?: string;
  lcuDetail?: string;
}

export interface SessionProjection {
  state: {
    heroId: string;
    band: RatingBand;
    stage: number;
    ownedAugments: OwnedAugmentView[];
    offeredAugments: string[];
    lastOfferedAugments?: OwnedAugmentView[];
    selectedTrackId: string | null;
    board: BoardView;
    hasLiveMatch: boolean;
  };
  plan: TacticalPlanView;
  ui: {
    showHud: boolean;
    showDrawer: boolean;
    drawerPinned: boolean;
    drawerOffsetX: number;
    drawerOffsetY: number;
    overlayInteractive: boolean;
    coachTip: string | null;
    byokConfigured?: boolean;
    shopWindowMode?: 'none' | 'fountain' | 'grayscreen';
  };
  sensors: SensorHealthView;
  champSelect?: ChampSelectRadarView | null;
}

export type SessionCommand =
  | { type: 'select_hero'; heroId: string }
  | { type: 'set_band'; band: RatingBand }
  | { type: 'select_track'; trackId: string | null }
  | { type: 'cycle_track' }
  | { type: 'lock_augment'; augmentId: string }
  | { type: 'remove_augment'; augmentId: string }
  | { type: 'replace_last_augment'; augmentId: string }
  | { type: 'offer_cards'; augmentIds: string[]; isReroll?: boolean }
  | { type: 'update_board'; patch: BoardPatchInput }
  | { type: 'load_preset'; presetId: string }
  | { type: 'toggle_hud' }
  | { type: 'toggle_drawer' }
  | { type: 'set_drawer_pinned'; pinned?: boolean }
  | { type: 'nudge_drawer_offset'; dx: number; dy: number; reset?: boolean }
  | { type: 'set_overlay_interactive'; interactive?: boolean }
  | { type: 'toggle_owned_item'; itemId: string }
  | { type: 'set_enemy_melee_count'; count: number | null }
  | { type: 'toggle_threat_tag'; tag: string }
  | { type: 'dismiss_offer' }
  | { type: 'trigger_rescan' }
  | { type: 'reset_match' };
