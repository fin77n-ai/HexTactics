import type { StatsDb } from '../types/domain';

async function fetchJson<T>(url: string): Promise<T> {
  const res = await fetch(url);
  if (!res.ok) {
    throw new Error(`Failed to fetch ${url}: ${res.status}`);
  }
  return (await res.json()) as T;
}

export async function loadStatsDb(basePath = '.'): Promise<StatsDb> {
  const [
    meta,
    heroesAll,
    heroesTop,
    augments,
    itemMetadata,
    itemRecipes,
    coreBuilds,
    heroAugmentsAll,
    heroAugmentsTop,
    heroItems,
    heroAugmentItems,
    compTracks,
    mayhemChampions,
  ] = await Promise.all([
    fetchJson<StatsDb['meta']>(`${basePath}/data/aramhex/meta.json`),
    fetchJson<StatsDb['heroesAll']>(`${basePath}/data/aramhex/heroes.json`),
    fetchJson<StatsDb['heroesTop']>(`${basePath}/data/aramhex/bands/top/heroes.json`),
    fetchJson<StatsDb['augments']>(`${basePath}/data/aramhex/augments.json`),
    fetchJson<StatsDb['itemMetadata']>(`${basePath}/data/aramhex/item_metadata.json`),
    fetchJson<StatsDb['itemRecipes']>(`${basePath}/data/aramhex/item_recipes.json`),
    fetchJson<StatsDb['coreBuilds']>(`${basePath}/data/aramhex/core_builds.json`),
    fetchJson<StatsDb['heroAugmentsAll']>(`${basePath}/data/aramhex/hero_augments.json`),
    fetchJson<StatsDb['heroAugmentsTop']>(`${basePath}/data/aramhex/bands/top/hero_augments.json`),
    fetchJson<StatsDb['heroItems']>(`${basePath}/data/aramhex/hero_item_recommendations.json`),
    fetchJson<StatsDb['heroAugmentItems']>(`${basePath}/data/aramhex/hero_augment_items.json`),
    fetchJson<StatsDb['compTracks']>(`${basePath}/data/comp_tracks.json`),
    fetchJson<StatsDb['mayhemChampions']>(`${basePath}/data/opgg/mayhem_champions.json`),
  ]);

  if (mayhemChampions.meta?.mode !== 'aram-mayhem') {
    throw new Error(
      `Invalid OP.GG dataset mode "${mayhemChampions.meta?.mode}": only pure "aram-mayhem" is allowed.`,
    );
  }

  // Merge extra_items_zh as fallback for starter/boot IDs not in item_metadata.json
  const mergedItemMetadata: StatsDb['itemMetadata'] = { ...itemMetadata };
  for (const [id, name] of Object.entries(mayhemChampions.extra_items_zh ?? {})) {
    if (!mergedItemMetadata[id]) {
      mergedItemMetadata[id] = {
        name,
        total: 0,
        category: 'extra_mayhem',
        icon: '',
      };
    }
  }

  return {
    meta,
    heroesAll,
    heroesTop,
    augments,
    itemMetadata: mergedItemMetadata,
    itemRecipes,
    coreBuilds,
    heroAugmentsAll,
    heroAugmentsTop,
    heroItems,
    heroAugmentItems,
    compTracks,
    mayhemChampions,
  };
}
