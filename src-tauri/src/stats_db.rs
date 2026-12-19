use crate::domain::{
    AramhexMeta, AugmentMeta, CompTracksConfig, CoreBuildEntry, HeroAugmentItemGroup,
    HeroAugmentStat, HeroItemStat, HeroSpellStat, HeroStat, ItemMeta, ItemRecipe,
    OpggMayhemDataset, StatBand,
};
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub struct StatsDb {
    pub meta: AramhexMeta,
    pub heroes_all: HashMap<String, HeroStat>,
    pub heroes_top: HashMap<String, HeroStat>,
    pub augments: HashMap<String, AugmentMeta>,
    pub item_metadata: HashMap<String, ItemMeta>,
    pub item_recipes: HashMap<String, ItemRecipe>,
    pub core_builds: HashMap<String, Vec<CoreBuildEntry>>,
    pub hero_augments_all: HashMap<String, HashMap<String, HeroAugmentStat>>,
    pub hero_augments_top: HashMap<String, HashMap<String, HeroAugmentStat>>,
    pub hero_spells_all: HashMap<String, HashMap<String, HeroSpellStat>>,
    pub hero_spells_top: HashMap<String, HashMap<String, HeroSpellStat>>,
    pub hero_items: HashMap<String, HashMap<String, HeroItemStat>>,
    pub hero_augment_items: HashMap<String, HashMap<String, HeroAugmentItemGroup>>,
    pub comp_tracks: CompTracksConfig,
    pub mayhem_champions: OpggMayhemDataset,
    champion_lookup: HashMap<String, String>,
}

fn read_json_file<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    // Strip optional UTF-8 BOM if present in generated PowerShell files
    let trimmed = raw.trim_start_matches('\u{feff}');
    serde_json::from_str(trimmed)
        .map_err(|e| format!("Failed to parse JSON {}: {e}", path.display()))
}

fn normalize_lookup_key(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && *c != '\'' && *c != '.' && *c != '_' && *c != '-')
        .flat_map(|c| c.to_lowercase())
        .collect()
}

impl StatsDb {
    pub fn load_from_root(project_root: &Path) -> Result<Self, String> {
        let data_dir = project_root.join("data");

        // Pure aram-mayhem guard (SPEC §0.6): reject regular ARAM contamination
        let forbidden_regular_aram = data_dir.join("opgg").join("aram_champions.json");
        if forbidden_regular_aram.exists() {
            return Err(
                "Forbidden regular ARAM file data/opgg/aram_champions.json detected!".to_string(),
            );
        }

        let aramhex_dir = data_dir.join("aramhex");
        let meta: AramhexMeta = read_json_file(&aramhex_dir.join("meta.json"))?;
        let heroes_all: HashMap<String, HeroStat> =
            read_json_file(&aramhex_dir.join("heroes.json"))?;
        let heroes_top: HashMap<String, HeroStat> =
            read_json_file(&aramhex_dir.join("bands").join("top").join("heroes.json"))?;
        let augments: HashMap<String, AugmentMeta> =
            read_json_file(&aramhex_dir.join("augments.json"))?;
        let mut item_metadata: HashMap<String, ItemMeta> =
            read_json_file(&aramhex_dir.join("item_metadata.json"))?;
        let item_recipes: HashMap<String, ItemRecipe> =
            read_json_file(&aramhex_dir.join("item_recipes.json"))?;
        let core_builds: HashMap<String, Vec<CoreBuildEntry>> =
            read_json_file(&aramhex_dir.join("core_builds.json"))?;
        let hero_augments_all: HashMap<String, HashMap<String, HeroAugmentStat>> =
            read_json_file(&aramhex_dir.join("hero_augments.json"))?;
        let hero_augments_top: HashMap<String, HashMap<String, HeroAugmentStat>> = read_json_file(
            &aramhex_dir
                .join("bands")
                .join("top")
                .join("hero_augments.json"),
        )?;
        let hero_spells_all: HashMap<String, HashMap<String, HeroSpellStat>> =
            read_json_file(&aramhex_dir.join("hero_spells.json"))?;
        let hero_spells_top: HashMap<String, HashMap<String, HeroSpellStat>> = read_json_file(
            &aramhex_dir
                .join("bands")
                .join("top")
                .join("hero_spells.json"),
        )?;
        let hero_items: HashMap<String, HashMap<String, HeroItemStat>> =
            read_json_file(&aramhex_dir.join("hero_item_recommendations.json"))?;
        let hero_augment_items: HashMap<String, HashMap<String, HeroAugmentItemGroup>> =
            read_json_file(&aramhex_dir.join("hero_augment_items.json"))?;
        let comp_tracks: CompTracksConfig = read_json_file(&data_dir.join("comp_tracks.json"))?;
        let mayhem_champions: OpggMayhemDataset =
            read_json_file(&data_dir.join("opgg").join("mayhem_champions.json"))?;

        if mayhem_champions.meta.mode != "aram-mayhem" {
            return Err(format!(
                "Invalid OP.GG dataset mode '{}': pure 'aram-mayhem' required",
                mayhem_champions.meta.mode
            ));
        }

        // Merge extra_items_zh fallback dictionary
        for (id, zh_name) in &mayhem_champions.extra_items_zh {
            item_metadata.entry(id.clone()).or_insert_with(|| ItemMeta {
                name: zh_name.clone(),
                total: 0,
                category: "extra_mayhem".to_string(),
                icon: String::new(),
                into: Vec::new(),
                types: Vec::new(),
            });
        }

        // Build multi-key champion lookup (CN title, CN name, OP.GG slug, numeric heroId)
        let mut champion_lookup = HashMap::new();
        for (hero_id, stat) in &heroes_all {
            champion_lookup.insert(hero_id.clone(), hero_id.clone());
            champion_lookup.insert(normalize_lookup_key(&stat.name), hero_id.clone());
            champion_lookup.insert(normalize_lookup_key(&stat.title), hero_id.clone());
        }
        for (hero_id, champ) in &mayhem_champions.champions {
            champion_lookup.insert(normalize_lookup_key(&champ.slug), hero_id.clone());
            champion_lookup.insert(normalize_lookup_key(&champ.name), hero_id.clone());
        }
        // Common Riot internal alias overrides (e.g. Wukong -> MonkeyKing -> 62)
        if heroes_all.contains_key("62") {
            champion_lookup.insert("monkeyking".to_string(), "62".to_string());
            champion_lookup.insert("wukong".to_string(), "62".to_string());
        }

        Ok(Self {
            meta,
            heroes_all,
            heroes_top,
            augments,
            item_metadata,
            item_recipes,
            core_builds,
            hero_augments_all,
            hero_augments_top,
            hero_spells_all,
            hero_spells_top,
            hero_items,
            hero_augment_items,
            comp_tracks,
            mayhem_champions,
            champion_lookup,
        })
    }

    pub fn resolve_hero_id(&self, raw_champion_name: &str) -> Option<String> {
        let stripped = raw_champion_name
            .strip_prefix("game_character_displayname_")
            .unwrap_or(raw_champion_name);
        let key = normalize_lookup_key(stripped);
        self.champion_lookup.get(&key).cloned()
    }

    pub fn hero_icon_url(hero_id: &str) -> String {
        format!(
            "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/champion-icons/{hero_id}.png"
        )
    }

    pub fn item_icon_url(&self, item_id: &str) -> String {
        self.item_metadata
            .get(item_id)
            .map(|m| m.icon.clone())
            .unwrap_or_default()
    }

    /// Resolve top summoner spell pair from `hero_spells_top` / `hero_spells_all`
    /// as enrichment/fallback when OP.GG summoner spell data is missing.
    pub fn top_summoner_spells(&self, hero_id: &str, band: StatBand) -> Vec<String> {
        let spell_map = match band {
            StatBand::Top => self
                .hero_spells_top
                .get(hero_id)
                .or_else(|| self.hero_spells_all.get(hero_id)),
            StatBand::All => self.hero_spells_all.get(hero_id),
        };
        let Some(map) = spell_map else {
            return Vec::new();
        };
        let min_games = match band {
            StatBand::Top => 50,
            StatBand::All => 200,
        };
        let best_pair = map
            .iter()
            .filter(|(_, s)| s.games >= min_games)
            .max_by(|a, b| {
                a.1.win_rate
                    .partial_cmp(&b.1.win_rate)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .or_else(|| map.iter().max_by_key(|(_, s)| s.games));
        let Some((pair_key, _)) = best_pair else {
            return Vec::new();
        };
        pair_key
            .split('+')
            .map(|id| match id.trim() {
                "1" => "净化".to_string(),
                "3" => "虚弱".to_string(),
                "4" => "闪现".to_string(),
                "6" => "疾跑".to_string(),
                "7" => "治疗".to_string(),
                "13" => "清晰术".to_string(),
                "14" => "点燃".to_string(),
                "21" => "屏障".to_string(),
                "32" => "雪球".to_string(),
                other => format!("召唤师技能 #{other}"),
            })
            .collect()
    }
}
